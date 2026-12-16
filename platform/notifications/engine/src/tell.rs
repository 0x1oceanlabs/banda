//! What is news to a Person in how their Tasks stand, and who is told: the
//! devices that take pushes, and the windows that hear.

use crate::{Pushes, Windows, tells_on};
use banda_kernel::{PersonId, ProjectId};
use banda_network::{Paired, Pushed};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::{AbortHandle, JoinHandle, JoinSet};
use ts_rs::TS;

/// A Task as it stands for its reader.
pub struct Standing {
    /// Which it is: a later push of the same takes the place of this one.
    pub task: String,
    /// How it stands, which this part only compares.
    pub stands: Value,
    /// What it calls them for; none while it calls them for nothing.
    pub call: Option<Called>,
}

impl Standing {
    /// Its call, as a window hears it.
    fn tell(&self) -> Option<Tell> {
        Some(Tell {
            task: self.task.clone(),
            chime: self.call.as_ref()?.chime,
        })
    }
}

/// The Projects of a Person's that were read now, each with its Tasks as
/// they stand.
pub type Read = HashMap<ProjectId, Vec<Standing>>;

/// A Task's call, in its App's words.
pub struct Called {
    pub title: String,
    pub project: String,
    pub chime: Chime,
    /// What it calls for, in a word: `Asks`, `Done`.
    pub what: &'static str,
    /// What it tells them as it calls.
    pub words: Option<String>,
    /// What a tap on it opens, as the page's `pane.pick` takes it.
    pub opens: Value,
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
    /// before that it does not leave it to this machine. `away` are
    /// their Projects in the archive, or whose folder is missing; one that
    /// could not be read this time is in neither.
    pub fn take(&mut self, read: Read, away: &[ProjectId], machine: Option<&str>) {
        let calling: Vec<_> = (read.values().flatten())
            .filter_map(Standing::tell)
            .collect();
        let began = self.news.began(read, away, machine);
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

/// What was known the last time; none before the first, which tells of
/// nothing: those called already.
struct News(Option<Known>);

#[derive(Default)]
struct Known {
    /// Where each Task stood, by its tag, and the Project it was in.
    stood: HashMap<String, (ProjectId, Value)>,
    /// The Projects that were away.
    away: HashSet<ProjectId>,
}

impl News {
    /// What a window and a push say of each Task in `read` that calls and stands
    /// elsewhere than before, on the machine called `machine`. One in a
    /// Project that was `away` called already, as those did before the
    /// first time (#3705).
    fn began(
        &mut self,
        read: Read,
        away: &[ProjectId],
        machine: Option<&str>,
    ) -> Vec<(Tell, Pushed)> {
        let first = self.0.is_none();
        let Known { stood, away: were } = self.0.get_or_insert_default();
        let began = (read.iter())
            .filter(|(project, _)| !first && !were.contains(project))
            .flat_map(|(_, tasks)| tasks)
            .filter(|task| stood.get(&task.task).map(|(_, stands)| stands) != Some(&task.stands))
            .filter_map(|task| {
                let said = said(&task.task, task.call.as_ref()?, machine);
                Some((task.tell()?, said))
            })
            .collect();
        // What is not read now stays as it was known: a Task may move out.
        stood.retain(|_, (project, _)| !read.contains_key(project));
        were.retain(|project| !read.contains_key(project));
        were.extend(away);
        for (project, tasks) in read {
            stood.extend((tasks.into_iter()).map(|task| (task.task, (project, task.stands))));
        }
        began
    }
}

/// What a push says of `task`, which makes `call` on the machine called
/// `machine`.
fn said(task: &str, call: &Called, machine: Option<&str>) -> Pushed {
    let at = machine.map_or(String::new(), |machine| format!(" on {machine}"));
    let words = (call.words.as_deref()).map_or(String::new(), |words| format!(": {words}"));
    Pushed {
        title: format!("{} · {}", call.title, call.project),
        body: format!("{}{at}{words}", call.what),
        tag: task.to_owned(),
        // In base64url, as the page's `PushTap.tsx` reads it.
        to: Some(format!(
            "./#go/{}",
            URL_SAFE_NO_PAD.encode(call.opens.to_string())
        )),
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

    /// A Task that stands at `stands`, and calls for `what` with `words`.
    fn task(task: &str, stands: u8, call: Option<(&'static str, Option<&str>)>) -> Standing {
        Standing {
            task: task.to_owned(),
            stands: json!(stands),
            call: call.map(|(what, words)| Called {
                title: "Deploy docs".to_owned(),
                project: "banda".to_owned(),
                chime: Chime::Done,
                what,
                words: words.map(str::to_owned),
                opens: json!({ "project": "01", "pane": { "kind": "a.pane" } }),
            }),
        }
    }

    #[test]
    fn a_push_says_the_task_what_happened_and_where() {
        let says = |what, words, machine| {
            let one = task("one", 1, Some((what, words)));
            said(&one.task, &one.call.unwrap(), machine)
        };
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

    #[test]
    fn a_task_is_told_of_as_it_begins_to_call_and_not_while_it_goes_on() {
        let (mut news, docs) = (News(None), ProjectId::new());
        let asks = || task("asks", 2, Some(("Asks", Some("Yes?"))));
        let mut told = |tasks: Vec<Standing>| -> Vec<String> {
            let read = HashMap::from([(docs, tasks)]);
            (news.began(read, &[], None).into_iter())
                .map(|(_, pushed)| format!("{}: {}", pushed.tag, pushed.body))
                .collect()
        };
        // The first time tells of none: what called already.
        assert!(told(vec![task("works", 1, None), asks()]).is_empty());
        // Nothing changed: nothing began.
        assert!(told(vec![task("works", 1, None), asks()]).is_empty());
        // The one at work is done, and a new one fails; the one that asked
        // goes on asking.
        let now = || {
            let done = task("works", 3, Some(("Done", None)));
            vec![done, asks(), task("new", 4, Some(("Failed", None)))]
        };
        assert_eq!(told(now()), ["works: Done", "new: Failed"]);
        assert!(told(now()).is_empty());
        // One that stands elsewhere and calls for nothing is no news; it is
        // once it calls again.
        assert!(told(vec![task("works", 1, None)]).is_empty());
        assert_eq!(
            told(now()),
            ["works: Done", "asks: Asks: Yes?", "new: Failed"]
        );
    }

    /// What calls in a Project as it comes back called already, though it
    /// was away from the start; a new Project's first call is news, and so
    /// is what begins to call once it is back.
    #[test]
    fn a_project_that_comes_back_tells_its_old_calls_no_more() {
        let (docs, site) = (ProjectId::new(), ProjectId::new());
        let mut news = News(None);
        let mut told = |read: &[(ProjectId, &[&str])], away: &[ProjectId]| -> Vec<String> {
            let done = |tag: &&str| task(tag, 3, Some(("Done", None)));
            let read = (read.iter())
                .map(|(project, tags)| (*project, tags.iter().map(done).collect()))
                .collect();
            (news.began(read, away, None).into_iter())
                .map(|(tell, _)| tell.task)
                .collect()
        };
        let none: [String; 0] = [];
        assert_eq!(told(&[(docs, &["old"])], &[site]), none);
        assert_eq!(told(&[], &[docs, site]), none);
        assert_eq!(told(&[(docs, &["old"]), (site, &["was"])], &[]), none);
        // `site` could not be read this time: nothing of it is news after.
        assert_eq!(told(&[(docs, &["old", "new"])], &[]), ["new"]);
        assert_eq!(told(&[(site, &["was"])], &[]), none);
        // A Task that moves to another Project does not call anew there,
        // nor does one that moves out of a Project that is away.
        assert_eq!(
            told(&[(docs, &["new"]), (site, &["was", "old"])], &[]),
            none
        );
        assert_eq!(told(&[(site, &["was", "old", "new"])], &[docs]), none);
        assert_eq!(told(&[(ProjectId::new(), &["first"])], &[docs]), ["first"]);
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
