//! What is news to a Person in how their Tasks stand, and who is told: the
//! devices that take pushes, and the windows that hear.

use crate::{Pushes, Windows, tells_on};
use banda_kernel::{PersonId, ProjectId};
use banda_network::{Paired, Pushed};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::{AbortHandle, JoinHandle, JoinSet};
use ts_rs::TS;

/// The Projects of a Person's that were read now, each with its Tasks that
/// call them.
pub type Read = HashMap<ProjectId, Vec<Called>>;

/// A Task's call, in its App's words.
pub struct Called {
    pub task: String,
    /// Whether it waits behind another call of its Task, as a second
    /// Question does: a notice of its own tells of it.
    pub behind: bool,
    pub chime: Chime,
    /// What calls, which tells one call of the Task from its next: a
    /// Question, or a turn that ended.
    pub by: String,
    /// When it began to call, in ms since the epoch.
    pub since: i64,
    pub title: String,
    pub project: String,
    /// What it calls for, in a word: `Asks`, `Done`.
    pub what: &'static str,
    /// What it tells them as it calls.
    pub words: Option<String>,
    /// What a tap on it opens, as the page's `pane.pick` takes it.
    pub opens: Value,
}

impl Called {
    /// The call, as a window hears it.
    fn tell(&self) -> Tell {
        Tell {
            task: self.task.clone(),
            chime: self.chime,
            by: Some(self.by.clone()),
        }
    }
}

/// How a Task calls its Person, as `[notify]` and `[sound]` name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "notifications/")]
pub enum Chime {
    Done,
    Asking,
    Failed,
}

/// A Task that calls you.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "notifications/")]
pub struct Tell {
    pub task: String,
    /// How it calls: what the window's own list says of it may be older.
    pub chime: Chime,
    /// What calls, as its App names it (`Stands.by`): a Task may ask two
    /// things at once. None of an engine from before it said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub by: Option<String>,
}

/// What this machine says to a window of the Tasks that call you.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "notifications/")]
pub enum Said {
    /// First, once: those that call you already. Whether to tell of each
    /// is the window's to say, which may have seen it begin; of what
    /// begins to call from now on, it is this machine's.
    Calling(Vec<Tell>),
    /// Those that begin to call you, for this device to tell you of.
    Tell(Vec<Tell>),
}

/// Tells each Person of each Task that begins to call them, for as long as
/// the engine runs: by `windows`, and by pushes. `read` hands a [`Teller`]
/// that Person's Tasks, for as long as it is let run: only while some
/// device of theirs takes pushes or has a window that hears.
pub fn start<R: Future<Output = ()> + Send + 'static>(
    paired: Paired,
    windows: Windows,
    read: impl Fn(PersonId, Teller) -> R + Send + 'static,
) -> JoinHandle<()> {
    let changes = [paired.changes(), windows.changes()];
    let (takers, hearers) = (paired.clone(), windows.clone());
    tokio::spawn(read_each(
        changes,
        move || {
            let mut told = hearers.persons();
            told.extend(takers.pushed().into_keys());
            told
        },
        move |person| read(person, Teller::new(paired.clone(), windows.clone(), person)),
    ))
}

/// How long a reading that broke waits before it begins again.
const AGAIN: Duration = Duration::from_secs(5);

/// Runs `read` for each Person `told` says, looking again at each of
/// `changes`: one of theirs at a time, ended as they are told no more, and
/// begun again where it broke, so nobody goes untold without a word.
async fn read_each<R: Future<Output = ()> + Send + 'static>(
    [mut devices, mut windows]: [watch::Receiver<u64>; 2],
    told: impl Fn() -> BTreeSet<PersonId>,
    read: impl Fn(PersonId) -> R,
) {
    // Each ends as this does.
    let mut reading = JoinSet::new();
    let mut read_now: HashMap<PersonId, AbortHandle> = HashMap::new();
    loop {
        let told = told();
        read_now.retain(|person, theirs| {
            let stays = told.contains(person);
            if !stays {
                theirs.abort();
            }
            stays && !theirs.is_finished()
        });
        for person in told {
            (read_now.entry(person)).or_insert_with(|| reading.spawn(read(person)));
        }
        tokio::select! {
            changed = devices.changed() => if changed.is_err() { return },
            changed = windows.changed() => if changed.is_err() { return },
            Some(ended) = reading.join_next() => {
                if let Err(error) = ended && error.is_panic() {
                    tracing::warn!(%error, "a Person's Tasks are not read: again in a moment");
                    tokio::time::sleep(AGAIN).await;
                }
            }
        }
    }
}

/// Tells one Person what is news in how their Tasks stand.
pub struct Teller {
    paired: Paired,
    windows: Windows,
    /// Whether a window came since [`Teller::take`] looked.
    changes: watch::Receiver<u64>,
    person: PersonId,
    news: News,
}

impl Teller {
    fn new(paired: Paired, windows: Windows, person: PersonId) -> Self {
        Teller {
            paired,
            changes: windows.changes(),
            windows,
            person,
            news: News(None),
        }
    }

    /// Returns as a window came or went: one that came waits for what
    /// [`Teller::take`] says it.
    pub async fn called_for(&mut self) {
        // It holds the sender itself, which never goes.
        let _ = self.changes.changed().await;
    }

    /// Takes `read`, the Person's Tasks as they stand now on the machine
    /// called `machine`, and tells what is news: by a push to each of their
    /// devices that takes pushes, and to each window that is to tell it
    /// ([`tells_on`]). What is held then is told of no more. A window
    /// that came since the last time hears instead what calls them now:
    /// before that it does not leave it to this machine. The reading began
    /// and ended at `times`, in ms since the epoch. `away` are their
    /// Projects in the archive, or whose folder is missing; `refused` those
    /// that could not be read, and are read again later: what begins to
    /// call there meanwhile is news then. One in none of these is gone.
    pub fn take(
        &mut self,
        read: Read,
        times: Range<i64>,
        away: &[ProjectId],
        refused: impl IntoIterator<Item = ProjectId>,
        machine: Option<&str>,
    ) {
        let calling = read.values().flatten().map(Called::tell).collect();
        let began = self.news.began(&read, times, away, refused, machine);
        let (tells, pushes): (Vec<_>, Vec<_>) = began.into_iter().unzip();
        let goes = |device| tells_on(&self.paired, self.person, device);
        self.changes.mark_unchanged();
        self.windows.tell(self.person, goes, calling, tells);
        if pushes.is_empty() {
            return;
        }
        let Pushes { devices, held } = Pushes::now(&self.paired, self.person);
        if held.is_some() {
            return;
        }
        for device in devices {
            for pushed in pushes.clone() {
                let paired = self.paired.clone();
                tokio::spawn(async move {
                    if let Err(refusal) = paired.push(device, &pushed).await {
                        tracing::info!(%device, %refusal.message, "a call was not pushed");
                    }
                });
            }
        }
    }
}

impl Drop for Teller {
    /// Its reading ended, or broke: no window goes on leaving it to this
    /// machine.
    fn drop(&mut self) {
        self.windows.let_go(self.person);
    }
}

/// How long after a call began a reading may not have it yet, in ms: the
/// call's time is its write's, which is kept, and heard of, a moment later.
const LATE: i64 = 5_000;

/// What was known the last time; none before the first, which tells of
/// nothing: those called already.
struct News(Option<Known>);

#[derive(Default)]
struct Known {
    /// When the last reading began, and the last that read each Project, or
    /// found it away.
    at: i64,
    read: HashMap<ProjectId, i64>,
    /// What each Task called for the last time it did.
    calls: HashMap<String, Last>,
}

/// What a Task called for, as it was read last.
#[derive(Default)]
struct Last {
    /// What called, one or more at a time, and since when each.
    each: Vec<(String, i64)>,
    /// The Project it calls in still, as that was read last.
    calls_in: Option<ProjectId>,
}

impl Known {
    /// Whether `call`, of a Task of `project` read by `now`, is none it
    /// knew.
    ///
    /// A Task that called already calls anew by something else, however
    /// long ago that began: another Question, or a turn that failed behind
    /// one. One that did not calls anew if that began since the last
    /// reading, so not as it comes out of the archive or is marked unread,
    /// nor as its Project comes back or comes here (#3705, #3715); a time
    /// to come is another machine's, which the Task came from.
    fn is_new(&self, project: ProjectId, call: &Called, now: i64) -> bool {
        let last = self.calls.get(&call.task);
        if let Some(last) = last
            && last.calls_in.is_some()
        {
            return last.each.iter().all(|(by, _)| *by != call.by)
                && last.each.iter().any(|(_, since)| call.since >= *since);
        }
        let read = self.read.get(&project).unwrap_or(&self.at);
        (read - LATE..=now).contains(&call.since)
            && last.is_none_or(|last| last.each.iter().all(|(_, since)| call.since > *since))
    }

    /// The clock was set back to `at`: what was known at a later time was
    /// known before now.
    fn set_back(&mut self, at: i64) {
        self.at = at;
        (self.read.values_mut()).for_each(|read| *read = at.min(*read));
        (self.calls.values_mut())
            .flat_map(|last| &mut last.each)
            .for_each(|(_, since)| *since = (at - LATE).min(*since));
    }
}

impl News {
    /// What a window and a push say of each call in `read`, a reading that
    /// began `at` and ended by `now`, that is none known before, on the
    /// machine called `machine`.
    fn began(
        &mut self,
        read: &Read,
        Range {
            start: at,
            end: now,
        }: Range<i64>,
        away: &[ProjectId],
        refused: impl IntoIterator<Item = ProjectId>,
        machine: Option<&str>,
    ) -> Vec<(Tell, Pushed)> {
        let first = self.0.is_none();
        let known = self.0.get_or_insert_default();
        if at < known.at {
            known.set_back(at);
        }
        let began = (read.iter())
            .flat_map(|(project, calls)| calls.iter().map(move |call| (*project, call, calls)))
            .filter(|(project, call, _)| !first && known.is_new(*project, call, now))
            .map(|(_, call, calls)| (call.tell(), said(call, calls, now, machine)))
            .collect();
        // What is not read now stays as it was known: a Task may move out.
        for last in known.calls.values_mut() {
            (last.calls_in).take_if(|project| read.contains_key(project) || away.contains(project));
        }
        known.at = at;
        // One refused is known as it was read before, and one never read as
        // calling nothing yet: not as of the later readings of others. One
        // that is gone is known no more.
        let refused = (refused.into_iter())
            .map(|project| (project, known.read.get(&project).copied().unwrap_or(at)));
        let seen = read.keys().chain(away).map(|&project| (project, at));
        known.read = refused.chain(seen).collect();
        let mut calling: HashMap<String, Last> = HashMap::new();
        for (&project, calls) in read {
            for call in calls {
                let last = calling.entry(call.task.clone()).or_default();
                last.calls_in = Some(project);
                (last.each).push((call.by.clone(), call.since.min(now)));
            }
        }
        known.calls.extend(calling);
        began
    }
}

/// How many calls of a Task a push names: past that it names none, so it
/// fits what a push holds.
const MOST: usize = 20;

/// What a push says of `call`, one of its Project's `calls` as they were
/// read by `at`, on the machine called `machine`.
fn said(call: &Called, calls: &[Called], at: i64, machine: Option<&str>) -> Pushed {
    // Its own first: the device keeps it with the notice.
    let others = (calls.iter()).filter(|one| one.task == call.task && one.by != call.by);
    let mut of_task = vec![call.by.clone()];
    of_task.extend(others.map(|one| one.by.clone()));
    let on = machine.map_or(String::new(), |machine| format!(" on {machine}"));
    let words = (call.words.as_deref()).map_or(String::new(), |words| format!(": {words}"));
    Pushed {
        title: format!("{} · {}", call.title, call.project),
        body: format!("{}{on}{words}", call.what),
        // A later push of the same tag takes the place of this one.
        tag: match call.behind {
            true => format!("{}:{}", call.task, call.by),
            false => call.task.clone(),
        },
        // In base64url, as the page's `PushTap.tsx` reads it.
        to: Some(format!(
            "./#go/{}",
            URL_SAFE_NO_PAD.encode(call.opens.to_string())
        )),
        calls: (of_task.len() <= MOST).then_some(of_task),
        at: Some(at),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use tokio::sync::oneshot::error::TryRecvError;
    use tokio::sync::{mpsc, oneshot};

    /// `task`'s call for `what` with `words`, which began at `since`.
    fn call(task: &str, since: i64, what: &'static str, words: Option<&str>) -> Called {
        Called {
            task: task.to_owned(),
            behind: false,
            chime: match what {
                "Asks" => Chime::Asking,
                "Failed" => Chime::Failed,
                _ => Chime::Done,
            },
            by: format!("{what} {since}"),
            since,
            title: "Deploy docs".to_owned(),
            project: "banda".to_owned(),
            what,
            words: words.map(str::to_owned),
            opens: json!({ "project": "01", "pane": { "kind": "a.pane" } }),
        }
    }

    #[test]
    fn a_push_says_the_task_what_happened_and_where() {
        let says = |what, words, machine| said(&call("one", 1, what, words), &[], 2, machine);
        let asks = says(
            "Asks",
            Some("Keep the old rows, or drop them?"),
            Some("arc"),
        );
        assert_eq!(asks.title, "Deploy docs · banda");
        assert_eq!(asks.body, "Asks on arc: Keep the old rows, or drop them?");
        assert_eq!(asks.tag, "one");
        // The tap opens what its App says it does, as the page's
        // `PushTap.tsx` reads it.
        let to = asks.to.unwrap();
        let went = URL_SAFE_NO_PAD.decode(to.strip_prefix("./#go/").unwrap());
        let went: Value = serde_json::from_slice(&went.unwrap()).unwrap();
        assert_eq!(
            went,
            json!({ "project": "01", "pane": { "kind": "a.pane" } })
        );

        assert_eq!(says("Done", None, Some("devbox")).body, "Done on devbox");
        // A machine with no name of its own says none.
        let failed = says("Failed", Some("Out of credit"), None);
        assert_eq!(failed.body, "Failed: Out of credit");
    }

    /// A push names all of its Task that calls as it is sent, and when:
    /// its own first, then the others', and no other Task's (#3776).
    #[test]
    fn a_push_says_what_of_its_task_calls() {
        let asks = |task: &str, since| Called {
            behind: since > 1,
            ..call(task, since, "Asks", None)
        };
        let calls = [asks("one", 1), asks("two", 9), asks("one", 2)];
        let pushed = said(&calls[2], &calls, 5, None);
        assert_eq!(pushed.tag, "one:Asks 2");
        assert_eq!(pushed.calls.unwrap(), ["Asks 2", "Asks 1"]);
        assert_eq!(pushed.at, Some(5));
        // Too many to name: it names none, and not some.
        let many: Vec<_> = (0..21).map(|since| asks("one", since)).collect();
        assert_eq!(said(&many[0], &many, 5, None).calls, None);
        assert!(said(&many[0], &many[..20], 5, None).calls.is_some());
    }

    /// A minute, in ms: readings so far apart that [`LATE`] tells nothing.
    const MINUTE: i64 = 60_000;

    /// The Projects read in one reading, each with its calls: the Task,
    /// when it began to call, and what for.
    type Calls<'a> = [(ProjectId, &'a [(&'a str, i64, &'static str)])];

    /// What `news` finds in `read`, a reading at `at`: each Task told of.
    fn told(news: &mut News, at: i64, read: &Calls<'_>, away: &[ProjectId]) -> Vec<String> {
        told_past(news, at, read, away, [])
    }

    /// As [`told`], where it could not read `refused`.
    fn told_past(
        news: &mut News,
        at: i64,
        read: &Calls<'_>,
        away: &[ProjectId],
        refused: impl IntoIterator<Item = ProjectId>,
    ) -> Vec<String> {
        let read = (read.iter())
            .map(|(project, calls)| {
                let calls =
                    (calls.iter()).map(|&(task, since, what)| call(task, since, what, None));
                (*project, calls.collect())
            })
            .collect();
        (news.began(&read, at..at, away, refused, None).into_iter())
            .map(|(tell, pushed)| {
                assert_eq!(tell.task, pushed.tag);
                format!("{}: {}", tell.task, pushed.body)
            })
            .collect()
    }

    const NONE: [String; 0] = [];

    #[test]
    fn a_task_is_told_of_as_it_begins_to_call_and_not_while_it_goes_on() {
        let (mut news, docs) = (News(None), ProjectId::new());
        let mut told = |at, calls: &[_]| told(&mut news, at, &[(docs, calls)], &[]);
        let asks = ("asks", 10, "Asks");
        // The first time tells of none: what called already.
        assert_eq!(told(MINUTE, &[asks]), NONE);
        // Nothing changed: nothing began.
        assert_eq!(told(2 * MINUTE, &[asks]), NONE);
        // One is done, and a new one fails; the one that asked goes on
        // asking. Once each, however soon it is read again.
        let done = ("works", 2 * MINUTE + 10, "Done");
        let now = [done, asks, ("new", 2 * MINUTE + 20, "Failed")];
        let at = 2 * MINUTE + 30;
        assert_eq!(told(at, &now), ["works: Done", "new: Failed"]);
        assert_eq!(told(at + 10, &now), NONE);
        // One that works again is done again, as soon as it may be.
        assert_eq!(told(at + 20, &[asks]), NONE);
        assert_eq!(
            told(at + 30, &[("works", at + 25, "Done")]),
            ["works: Done"]
        );
        // One read a moment after its call was written, as the reading
        // before it began already, is told of all the same.
        let late = ("late", 3 * MINUTE - 100, "Done");
        assert_eq!(told(3 * MINUTE, &[asks]), NONE);
        assert_eq!(told(3 * MINUTE + 50, &[asks, late]), ["late: Done"]);
    }

    /// A Project refused, since the engine began or since it was read, and
    /// read long after, tells of what began to call meanwhile, though
    /// others were read and it was refused again; not of what called before
    /// (#5030).
    #[test]
    fn a_call_in_a_project_refused_a_while_is_news_as_it_is_read() {
        let [docs, code, site] = [(); 3].map(|()| ProjectId::new());
        let mut news = News(None);
        let none: &Calls<'_> = &[(docs, &[]), (site, &[])];
        assert_eq!(told(&mut news, MINUTE, none, &[]), NONE);
        for at in [MINUTE, 3 * MINUTE, 4 * MINUTE] {
            let read: &Calls<'_> = &[(docs, &[])];
            assert_eq!(told_past(&mut news, at, read, &[], [code, site]), NONE);
        }
        let old = ("old", 10, "Asks");
        let read: &Calls<'_> = &[
            (code, &[old, ("one", 2 * MINUTE, "Asks")]),
            (site, &[("two", 2 * MINUTE, "Asks")]),
        ];
        let mut tells = told(&mut news, 5 * MINUTE, read, &[]);
        tells.sort();
        assert_eq!(tells, ["one: Asks", "two: Asks"]);
        // One refused, and gone since, tells no old call as it comes back.
        let (docs_only, gone): (&Calls<'_>, _) = (&[(docs, &[])], ProjectId::new());
        let tells = told_past(&mut news, 6 * MINUTE, docs_only, &[], [gone]);
        assert_eq!(tells, NONE);
        assert_eq!(told(&mut news, 9 * MINUTE, docs_only, &[]), NONE);
        let read: &Calls<'_> = &[(gone, &[("three", 7 * MINUTE, "Asks")])];
        assert_eq!(told(&mut news, 9 * MINUTE + 10, read, &[]), NONE);
    }

    /// Out of the archive, or marked unread, a Task calls as it did: not
    /// anew (#3715).
    #[test]
    fn a_call_that_comes_back_is_no_news() {
        let (mut news, docs) = (News(None), ProjectId::new());
        let mut told = |at, calls: &[_]| told(&mut news, at, &[(docs, calls)], &[]);
        assert_eq!(told(MINUTE, &[]), NONE);
        let done = ("done", MINUTE + 10, "Done");
        assert_eq!(told(MINUTE + 20, &[done]), ["done: Done"]);
        // At once, and long after.
        assert_eq!(told(MINUTE + 30, &[]), NONE);
        assert_eq!(told(MINUTE + 40, &[done]), NONE);
        assert_eq!(told(9 * MINUTE, &[]), NONE);
        assert_eq!(told(10 * MINUTE, &[done]), NONE);
    }

    /// A Question asked while another waits is told of as it is asked, by a
    /// notice of its own, and not again as the first is answered (#3760).
    #[test]
    fn a_question_behind_another_is_told_of_as_it_is_asked() {
        let (mut news, docs) = (News(None), ProjectId::new());
        // The push of each call told of: its tag and its words.
        let mut told = |at, asks: &[i64]| -> Vec<(String, String)> {
            let calls = asks.iter().enumerate().map(|(nth, &since)| Called {
                by: since.to_string(),
                behind: nth > 0,
                ..call("one", since, "Asks", Some(&format!("{since}?")))
            });
            let read = HashMap::from([(docs, calls.collect())]);
            (news.began(&read, at..at, &[], [], None).into_iter())
                .map(|(tell, pushed)| {
                    assert_eq!(tell.task, "one");
                    assert!(pushed.body.contains(&tell.by.unwrap()));
                    (pushed.tag, pushed.body)
                })
                .collect()
        };
        let push = |tag: &str, body: &str| (tag.to_owned(), body.to_owned());
        assert_eq!(told(0, &[]), []);
        assert_eq!(told(20, &[10]), [push("one", "Asks: 10?")]);
        assert_eq!(told(40, &[10, 30]), [push("one:30", "Asks: 30?")]);
        assert_eq!(told(50, &[10, 30]), []);
        // Two more at once, as the first is answered.
        assert_eq!(
            told(70, &[30, 60, 61]),
            [push("one:60", "Asks: 60?"), push("one:61", "Asks: 61?")]
        );
        // All but the last are answered, and it is asked still.
        assert_eq!(told(MINUTE, &[61]), []);
        // Out of the archive they call as they did.
        assert_eq!(told(MINUTE + 10, &[]), []);
        assert_eq!(told(MINUTE + 20, &[61]), []);
    }

    /// What calls behind something else is told of as it comes to the
    /// front, if it began no earlier: at the same time too.
    #[test]
    fn a_turn_that_failed_behind_a_question_is_told_of_once_that_goes() {
        let (mut news, docs) = (News(None), ProjectId::new());
        let mut told = |at, calls: &[_]| told(&mut news, at, &[(docs, calls)], &[]);
        assert_eq!(told(MINUTE, &[]), NONE);
        let asks = ("one", MINUTE + 10, "Asks");
        assert_eq!(told(MINUTE + 20, &[asks]), ["one: Asks"]);
        let failed = ("one", MINUTE + 10, "Failed");
        assert_eq!(told(9 * MINUTE, &[failed]), ["one: Failed"]);
        // A Question taken back shows the failure told of already.
        let asks = ("one", 10 * MINUTE, "Asks");
        assert_eq!(told(10 * MINUTE + 10, &[asks]), ["one: Asks"]);
        assert_eq!(told(11 * MINUTE, &[failed]), NONE);
    }

    /// A turn's call that goes on is one call, though a sub-agent of it
    /// ends once more and its time moves.
    #[test]
    fn a_call_that_goes_on_from_a_later_time_is_no_news() {
        let (mut news, docs) = (News(None), ProjectId::new());
        let mut told = |at, since: Option<i64>| {
            let calls = since.map(|since| Called {
                by: "its turn".to_owned(),
                ..call("one", since, "Done", None)
            });
            let read = HashMap::from([(docs, calls.into_iter().collect())]);
            news.began(&read, at..at, &[], [], None).len()
        };
        assert_eq!(told(MINUTE, None), 0);
        assert_eq!(told(MINUTE + 20, Some(MINUTE + 10)), 1);
        assert_eq!(told(2 * MINUTE + 20, Some(2 * MINUTE + 10)), 0);
        // It works on after its turn, and is done once more.
        assert_eq!(told(3 * MINUTE, None), 0);
        assert_eq!(told(4 * MINUTE + 20, Some(4 * MINUTE + 10)), 1);
    }

    /// A call that begins while the Tasks are read, however long that
    /// takes, is told of.
    #[test]
    fn a_call_made_in_a_long_reading_is_told_of() {
        let (mut news, docs) = (News(None), ProjectId::new());
        let mut told = |times, calls| {
            let read = HashMap::from([(docs, calls)]);
            news.began(&read, times, &[], [], None).len()
        };
        assert_eq!(told(0..10, Vec::new()), 0);
        let done = vec![call("one", MINUTE, "Done", None)];
        assert_eq!(told(20..2 * MINUTE, done), 1);
    }

    /// The clock was an hour ahead, and is set right: what calls from then
    /// on is told of.
    #[test]
    fn a_clock_set_back_loses_no_call() {
        let (mut news, docs) = (News(None), ProjectId::new());
        let mut told = |at, calls: &[_]| told(&mut news, at, &[(docs, calls)], &[]);
        let hour = 60 * MINUTE;
        assert_eq!(told(hour, &[]), NONE);
        let asks = ("one", hour + 10, "Asks");
        assert_eq!(told(hour + 20, &[asks]), ["one: Asks"]);
        let (next, done) = (("one", MINUTE, "Asks"), ("two", MINUTE, "Done"));
        assert_eq!(told(MINUTE + 10, &[next, done]), ["one: Asks", "two: Done"]);
        // So is what calls after one asked by the clock as it was, which a
        // reading by the right one found still there.
        let ahead = ("three", hour, "Asks");
        assert_eq!(told(MINUTE + 20, &[ahead]), NONE);
        let next = ("three", MINUTE + 30, "Asks");
        assert_eq!(told(MINUTE + 40, &[next]), ["three: Asks"]);
    }

    /// What calls in a Project as it comes back, or comes here, called
    /// already; what begins to call just as it does is news, and so is a
    /// new Project's first call.
    #[test]
    fn a_project_that_comes_back_tells_its_old_calls_no_more() {
        let (docs, site) = (ProjectId::new(), ProjectId::new());
        let mut news = News(None);
        // Of these two, one not said is refused.
        let mut told = |at, read: &Calls<'_>, away: &[ProjectId]| {
            let said = |project: &ProjectId| {
                away.contains(project) || read.iter().any(|(one, _)| one == project)
            };
            let refused = [docs, site].into_iter().filter(|one| !said(one));
            told_past(&mut news, at, read, away, refused)
        };
        let old = ("old", 10, "Done");
        let was = ("was", 20, "Done");
        assert_eq!(told(MINUTE, &[(docs, &[old])], &[site]), NONE);
        // What was done while its Project was away is old as it comes back.
        let away = ("away", MINUTE + 10, "Done");
        assert_eq!(told(2 * MINUTE, &[], &[docs, site]), NONE);
        let (all, sites) = ([old, away], [was, ("just", 3 * MINUTE - 10, "Asks")]);
        assert_eq!(
            told(3 * MINUTE, &[(docs, &all), (site, &sites)], &[]),
            ["just: Asks"]
        );
        // `site` could not be read this time: what it told is old, and what
        // began meanwhile is news as it is read.
        assert_eq!(told(4 * MINUTE, &[(docs, &all)], &[]), NONE);
        let meanwhile = ("meanwhile", 3 * MINUTE + 30_000, "Failed");
        let sites = [was, sites[1], meanwhile];
        assert_eq!(
            told(5 * MINUTE, &[(docs, &all), (site, &sites)], &[]),
            ["meanwhile: Failed"]
        );
        // One told of, and in the archive since its Project could not be
        // read, is old as both are back.
        let told_of = ("brief", 5 * MINUTE + 10, "Done");
        assert_eq!(
            told(5 * MINUTE + 20, &[(site, &[told_of])], &[]),
            ["brief: Done"]
        );
        assert_eq!(told(5 * MINUTE + 30, &[(site, &[])], &[]), NONE);
        assert_eq!(told(5 * MINUTE + 50_000, &[(docs, &all)], &[]), NONE);
        assert_eq!(told(5 * MINUTE + 55_000, &[(site, &[told_of])], &[]), NONE);
        // A Task that moves to another Project does not call anew there.
        assert_eq!(told(6 * MINUTE, &[(docs, &[]), (site, &[old])], &[]), NONE);
        // One that lands here with its past tells none of it.
        let new = ProjectId::new();
        assert_eq!(
            told(7 * MINUTE, &[(new, &[("past", 30, "Done")])], &[]),
            NONE
        );
        // Nor does one from a machine whose clock is ahead; its next call is
        // told of all the same.
        let from = ProjectId::new();
        let ahead = [("ahead", 9 * MINUTE, "Done")];
        assert_eq!(told(7 * MINUTE, &[(from, &ahead)], &[]), NONE);
        let next = [("ahead", 7 * MINUTE + 10, "Asks")];
        assert_eq!(
            told(7 * MINUTE + 20, &[(from, &next)], &[]),
            ["ahead: Asks"]
        );
        let first = [("first", 8 * MINUTE - 10, "Done")];
        assert_eq!(
            told(8 * MINUTE, &[(ProjectId::new(), &first)], &[]),
            ["first: Done"]
        );
    }

    /// One whose reading broke is read again, and one who takes no more
    /// pushes is read no more.
    #[tokio::test(start_paused = true)]
    async fn a_person_is_read_while_they_take_pushes_and_again_after_it_broke() {
        let person = PersonId::new();
        let (changed, changes) = watch::channel(0);
        let (_windows, windows) = watch::channel(0);
        let takers = Arc::new(Mutex::new(BTreeSet::from([person])));
        let (began, mut begins) = mpsc::channel(8);
        let (said, first) = (takers.clone(), AtomicBool::new(true));
        tokio::spawn(read_each(
            [changes, windows],
            move || said.lock().unwrap().clone(),
            move |_| {
                let (began, breaks) = (began.clone(), first.swap(false, Ordering::SeqCst));
                async move {
                    // Dropped as the reading ends.
                    let (reads, held) = oneshot::channel::<()>();
                    began.send(held).await.unwrap();
                    assert!(!breaks, "the first reading breaks");
                    std::future::pending::<()>().await;
                    drop(reads);
                }
            },
        ));
        assert!(begins.recv().await.unwrap().await.is_err());
        let mut again = begins.recv().await.expect("read again");
        // Nothing about them changed: their reading goes on.
        changed.send_modify(|count| *count += 1);
        tokio::time::sleep(AGAIN).await;
        assert!(matches!(again.try_recv(), Err(TryRecvError::Empty)));
        // They take no more.
        takers.lock().unwrap().clear();
        changed.send_modify(|count| *count += 1);
        assert!(again.await.is_err());
    }
}
