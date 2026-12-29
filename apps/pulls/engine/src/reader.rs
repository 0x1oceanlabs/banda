//! One reader for a Project's pull requests (ADR 0076, decision 2): it
//! reads GitHub while something follows the Project, at T3 Code's pace,
//! and tells each follower the list as it changes.

use crate::github::{self, Missed};
use crate::judge;
use crate::model::{By, Listed, Need, Pull, PullRef, Snapshot, State, Turn};
use crate::news;
use crate::store::{self, Row};
use banda_kernel::{Error, ModuleProject, Participant, Stream, WeakModuleProject};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{Notify, mpsc, watch};

/// An open pull request is read every minute…
pub const OPEN: i64 = 60_000;
/// …or every five once none of a Project's changed for half an hour.
pub const QUIET: i64 = 300_000;
pub const QUIET_AFTER: i64 = 30 * 60_000;
/// How long it waits when GitHub asks it to.
pub const PAUSE: i64 = 10 * 60_000;
/// How long a merged or closed pull request stays in the list.
pub const LANDED_FOR: i64 = 24 * 60 * 60_000;

/// What a Project's reader holds. It holds the Project weakly: what hears
/// the log for it, and the module's own list of them, keep no Project
/// open, so one removed or let go of closes.
pub struct Live {
    project: WeakModuleProject,
    gh: PathBuf,
    /// None until the first list is made.
    listed: watch::Sender<Option<Arc<Listed>>>,
    wake: Notify,
    /// Read every open one at the next turn of the loop, as after a push.
    force: AtomicBool,
    reading: Mutex<bool>,
    /// A Task waits on an open pull request (ADR 0159, decision 4), as
    /// the last turn found: it is read with no window too.
    watches: AtomicBool,
    /// The Threads whose Agent works now.
    pub(crate) working: Mutex<HashSet<String>>,
    state: Mutex<Read>,
    /// What GitHub was asked for and nothing is kept of since; a list
    /// waits on it for an answer that is on its way.
    asked: watch::Sender<Asked>,
}

#[derive(Clone, Default)]
struct Asked {
    /// Each pull request GitHub is asked for now, or was in vain: until an
    /// answer is kept, it is not due again before [`OPEN`].
    pulls: HashMap<PullRef, Ask>,
    /// Until when each host asked to be left alone.
    paused: HashMap<String, i64>,
}

impl Asked {
    /// `pull` is asked for now: its answer is on its way.
    fn on_its_way(&self, pull: &PullRef) -> bool {
        self.pulls.get(pull).is_some_and(|ask| ask.asking > 0)
    }

    /// How long its host is still to be left alone.
    fn pause(&self, pull: &PullRef, now: i64) -> i64 {
        (self.paused.get(&pull.host)).map_or(0, |until| (until - now).max(0))
    }

    /// How long until `pull` may be asked for again.
    fn held(&self, pull: &PullRef, now: i64) -> i64 {
        let ask = self.pulls.get(pull).map_or(0, |ask| ask.held(now));
        ask.max(self.pause(pull, now))
    }
}

#[derive(Clone, Copy, Default)]
struct Ask {
    /// How many ask for it now: a refresh asks beside another.
    asking: usize,
    /// When the last of them asked.
    at: i64,
}

impl Ask {
    /// How long until it may be asked for again: from when it was asked,
    /// as an answer's age is, so all of a host go in one query.
    fn held(self, now: i64) -> i64 {
        if self.asking > 0 {
            return OPEN;
        }
        let wait = self.at + OPEN - now;
        // A clock set back holds nothing.
        if wait <= OPEN { wait.max(0) } else { 0 }
    }
}

/// `pulls`, being asked for: over once dropped, also where who asked let
/// go of it halfway, so no list waits for it for ever.
struct Asking<'a> {
    asked: &'a watch::Sender<Asked>,
    pulls: Vec<PullRef>,
}

impl<'a> Asking<'a> {
    /// Asks for `pulls`, but for those another asks for now; forced, for
    /// each.
    fn new(
        asked: &'a watch::Sender<Asked>,
        mut pulls: Vec<PullRef>,
        now: i64,
        force: bool,
    ) -> Self {
        asked.send_modify(|asked| {
            pulls.retain(|pull| force || !asked.on_its_way(pull));
            for pull in &pulls {
                let ask = asked.pulls.entry(pull.clone()).or_default();
                *ask = Ask {
                    asking: ask.asking + 1,
                    at: now,
                };
            }
        });
        Asking { asked, pulls }
    }

    /// An answer is kept of `found`: nothing asks for them in vain.
    fn kept(self, found: &HashMap<PullRef, Snapshot>) {
        self.asked
            .send_modify(|asked| asked.pulls.retain(|pull, _| !found.contains_key(pull)));
    }
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.asked.send_modify(|asked| {
            for pull in &self.pulls {
                if let Some(ask) = asked.pulls.get_mut(pull) {
                    ask.asking = ask.asking.saturating_sub(1);
                }
            }
        });
    }
}

/// How the last read went.
#[derive(Default)]
struct Read {
    missing: Option<String>,
    synced_at: Option<i64>,
}

impl Live {
    pub fn new(project: &ModuleProject, gh: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            project: project.downgrade(),
            gh,
            listed: watch::Sender::new(None),
            wake: Notify::new(),
            force: AtomicBool::new(false),
            reading: Mutex::new(false),
            watches: AtomicBool::new(false),
            working: Mutex::new(HashSet::new()),
            state: Mutex::new(Read::default()),
            asked: watch::Sender::new(Asked::default()),
        })
    }

    /// The Project, while it is open.
    fn project(&self) -> Result<ModuleProject, Error> {
        self.project.upgrade().ok_or(Error::Closed)
    }

    /// Says something changed: a link, a turn, a push, the Project opened.
    /// With `force`, every open one is read again now. It reads while
    /// something follows the list or a pull request is watched.
    pub fn poke(self: &Arc<Self>, force: bool) {
        if force {
            self.force.store(true, Ordering::Relaxed);
        }
        self.read_on();
    }

    /// Starts reading, or reads now if it does already.
    fn read_on(self: &Arc<Self>) {
        let mut reading = self.reading.lock().unwrap();
        if *reading {
            self.wake.notify_one();
        } else {
            *reading = true;
            tokio::spawn(self.clone().read_while_followed());
        }
    }

    /// The list now, and again each time it changes, more than by when
    /// GitHub was read. It reads while one of these is held.
    pub fn stream(self: &Arc<Self>) -> Stream {
        let mut listed = self.listed.subscribe();
        self.read_on();
        // One list waits at a time; a newer one replaces it.
        let (say, heard) = mpsc::channel(1);
        tokio::spawn(async move {
            let mut told: Option<Arc<Listed>> = None;
            loop {
                let now = listed.borrow_and_update().clone();
                if let Some(now) = now
                    && !told.as_deref().is_some_and(|told| same(told, &now))
                {
                    let Ok(said) = serde_json::to_value(&*now) else {
                        return;
                    };
                    if say.send(said).await.is_err() {
                        return;
                    }
                    told = Some(now);
                }
                tokio::select! {
                    changed = listed.changed() => if changed.is_err() {
                        return;
                    },
                    () = say.closed() => return,
                }
            }
        });
        heard
    }

    /// The list as it is kept now, the links not read yet read first; but
    /// for those just asked for in vain, and those whose host asked to be
    /// left alone.
    pub async fn list(&self) -> Result<Listed, Error> {
        let rows = self.project()?.read(store::links).await?;
        let mut read = false;
        loop {
            // As it stood before what is kept is read: an answer kept in
            // between is met on the next round.
            let asked = self.asked.borrow().clone();
            let unread = self.unread(&rows).await?;
            let now = banda_kernel::now_ms();
            let (coming, mut free): (Vec<_>, Vec<_>) =
                (unread.into_iter()).partition(|pull| asked.on_its_way(pull));
            free.retain(|pull| asked.held(pull, now) == 0);
            // Once a list: with hosts that do not answer, the first may
            // be due again as the last ends.
            if !read && !free.is_empty() {
                read = true;
                self.read(free, false).await?;
                // The loop, where it runs, left them alone meanwhile.
                if *self.reading.lock().unwrap() {
                    self.wake.notify_one();
                }
                continue;
            }
            if coming.is_empty() {
                break;
            }
            let _ = (self.asked.subscribe())
                .wait_for(|asked| !coming.iter().any(|pull| asked.on_its_way(pull)))
                .await;
        }
        self.compose().await
    }

    async fn read_while_followed(self: Arc<Self>) {
        loop {
            let now = banda_kernel::now_ms();
            let next = match self.turn(now).await {
                Ok(next) => next,
                // Its Project closed: the list ends, and what follows it.
                Err(Error::Closed) => {
                    *self.reading.lock().unwrap() = false;
                    return;
                }
                Err(error) => {
                    tracing::warn!(%error, "the pull requests were not read");
                    Some(Duration::from_millis(OPEN as u64))
                }
            };
            let watches = self.watches.load(Ordering::Relaxed);
            let poked = rest(&self.wake, &self.listed, watches, next).await;
            let mut reading = self.reading.lock().unwrap();
            // A poke since the rest counts too: what poked it may be a
            // pull request to watch.
            let poked = poked || pin!(self.wake.notified()).enable();
            if !poked && !watches && self.listed.receiver_count() == 0 {
                *reading = false;
                return;
            }
        }
    }

    /// One turn of the loop: reads what is due, tells the list, and says
    /// when the next is due.
    async fn turn(&self, now: i64) -> Result<Option<Duration>, Error> {
        let force = self.force.swap(false, Ordering::Relaxed);
        // Before what is kept is read, as in `list`.
        let asked = self.asked.borrow().clone();
        let rows = self.project()?.read(store::links).await?;
        let known = self.known(&rows).await?;
        let due = due(&known, &asked, now, force);
        if !due.is_empty() {
            self.read(due, force).await?;
        }
        let listed = self.compose().await?;
        self.listed.send_if_modified(|was| {
            let changed = was.as_deref() != Some(&listed);
            if changed {
                *was = Some(Arc::new(listed));
            }
            changed
        });
        let known = self.known(&rows).await?;
        self.watches
            .store(crate::watch::open(&rows, &known), Ordering::Relaxed);
        let asked = self.asked.borrow();
        Ok(next(&known, &asked, banda_kernel::now_ms()))
    }

    /// Each linked pull request, once, with what was kept of it.
    async fn known(&self, rows: &[Row]) -> Result<Vec<(PullRef, Option<(Snapshot, bool)>)>, Error> {
        let pulls: Vec<PullRef> = unique(rows);
        self.project()?
            .read(move |sql| {
                pulls
                    .into_iter()
                    .map(|pull| {
                        let kept = store::read(sql, &pull)?;
                        Ok((pull, kept))
                    })
                    .collect()
            })
            .await
    }

    async fn unread(&self, rows: &[Row]) -> Result<Vec<PullRef>, Error> {
        let known = self.known(rows).await?;
        Ok(known
            .into_iter()
            .filter(|(_, kept)| kept.is_none())
            .map(|(pull, _)| pull)
            .collect())
    }

    /// Reads `pulls` from GitHub, a query a host, and keeps what it says;
    /// but for those another reads now, unless by `force`.
    async fn read(&self, pulls: Vec<PullRef>, force: bool) -> Result<(), Error> {
        let mut hosts: BTreeMap<String, Vec<PullRef>> = BTreeMap::new();
        for pull in pulls {
            hosts.entry(pull.host.clone()).or_default().push(pull);
        }
        for (host, pulls) in hosts {
            let now = banda_kernel::now_ms();
            let asking = Asking::new(&self.asked, pulls, now, force);
            if asking.pulls.is_empty() {
                continue;
            }
            match github::read(&self.gh, &asking.pulls, now).await {
                Ok(read) => {
                    {
                        let mut state = self.state.lock().unwrap();
                        state.missing = None;
                        state.synced_at = Some(now);
                    }
                    let found = read.pulls;
                    let project = self.project()?;
                    let author = Participant::Person(project.owner());
                    let found = project
                        .write(move |tx| {
                            let rows = store::links(tx.sql())?;
                            for (pull, snapshot) in &found {
                                let was = store::read(tx.sql(), pull)?;
                                // Two reads at once: the older one, kept
                                // last, would say what did not happen.
                                if was
                                    .as_ref()
                                    .is_some_and(|(was, _)| was.synced_at > snapshot.synced_at)
                                {
                                    continue;
                                }
                                let was_read = was.as_ref().map(|(was, _)| was);
                                let news = news::news(was_read, snapshot);
                                let snapshot = &Snapshot {
                                    checks_due: news::due(was_read, snapshot),
                                    end_said: news::end_said(was_read, snapshot),
                                    ..snapshot.clone()
                                };
                                store::keep(tx.sql(), pull, snapshot)?;
                                if crate::watch::told(&rows, pull) == Some(true) {
                                    crate::stands::say(tx, author, pull, snapshot, false)?;
                                }
                                let url = pull.url();
                                // Merged or closed in this read: once, as
                                // one read so before stays so.
                                let open = |read: &Snapshot| read.state == State::Open;
                                let ended = !open(snapshot)
                                    && was.as_ref().is_none_or(|(was, _)| open(was));
                                for news in news {
                                    tx.say(&news.fact(pull, &url, snapshot), Some(&url), author)?;
                                }
                                // Merged or closed, it is waited on no
                                // more: after its news, so that is told,
                                // and with no news too, as one first read
                                // so.
                                for row in rows.iter().filter(|row| ended && row.pull == *pull) {
                                    crate::watch::ask(tx, author, &row.thread, pull, false)?;
                                }
                            }
                            Ok(found)
                        })
                        .await?;
                    asking.kept(&found);
                }
                Err(missed) => {
                    if missed == Missed::RateLimited {
                        self.asked.send_modify(|asked| {
                            asked.paused.insert(host, now + PAUSE);
                        });
                    }
                    tracing::info!(missed = %missed.words(), "GitHub was not read");
                    self.state.lock().unwrap().missing = Some(missed.words());
                }
            }
        }
        Ok(())
    }

    /// The list from what is kept, and who works now.
    async fn compose(&self) -> Result<Listed, Error> {
        let rows = self.project()?.read(store::links).await?;
        let known: HashMap<PullRef, Snapshot> = self
            .known(&rows)
            .await?
            .into_iter()
            .filter_map(|(pull, kept)| Some((pull, kept?.0)))
            .collect();
        let working = self.working.lock().unwrap().clone();
        let state = self.state.lock().unwrap();
        let mut listed = list(&rows, &known, &working, banda_kernel::now_ms());
        listed.missing = state.missing.clone();
        listed.synced_at = state.synced_at;
        Ok(listed)
    }
}

/// Whether two lists say the same but for when GitHub was read, which
/// moves with each read, each minute.
fn same(a: &Listed, b: &Listed) -> bool {
    let unread = |listed: &Listed| {
        let mut listed = listed.clone();
        listed.synced_at = None;
        for snapshot in listed
            .pulls
            .iter_mut()
            .filter_map(|it| it.snapshot.as_mut())
        {
            snapshot.synced_at = 0;
        }
        listed
    };
    unread(a) == unread(b)
}

/// Rests until `next`, an hour with none, or until it is poked: true then.
/// Where nothing is watched, it ends too as no one follows `listed`.
async fn rest<T>(
    wake: &Notify,
    listed: &watch::Sender<T>,
    watches: bool,
    next: Option<Duration>,
) -> bool {
    tokio::select! {
        () = tokio::time::sleep(next.unwrap_or(Duration::from_secs(3600))) => false,
        () = wake.notified() => true,
        () = listed.closed(), if !watches => false,
    }
}

/// Each pull request `rows` link, once, in the order first linked.
fn unique(rows: &[Row]) -> Vec<PullRef> {
    let mut seen = HashSet::new();
    rows.iter()
        .filter(|row| seen.insert(row.pull.clone()))
        .map(|row| row.pull.clone())
        .collect()
}

/// The Task that works on `pull`, of every live link: none where none
/// links it.
pub fn task_of(rows: &[Row], pull: &PullRef) -> Option<String> {
    let linking: Vec<&Row> = rows.iter().filter(|row| row.pull == *pull).collect();
    owner(&linking).map(|row| row.thread.clone())
}

/// The Task that works on a pull request, of the rows that link it: the
/// one that made it, or else the last that linked it.
pub fn owner<'a>(linking: &[&'a Row]) -> Option<&'a Row> {
    linking
        .iter()
        .find(|row| row.by != By::Person)
        .or(linking.last())
        .copied()
}

/// How often the open ones are read: every minute, or every five once
/// none changed for half an hour.
fn every(known: &[(PullRef, Option<(Snapshot, bool)>)], now: i64) -> i64 {
    let newest = known
        .iter()
        .filter_map(|(_, kept)| kept.as_ref())
        .filter(|(snapshot, _)| snapshot.state == State::Open)
        .map(|(snapshot, _)| snapshot.updated_at)
        .max();
    match newest {
        Some(newest) if now - newest >= QUIET_AFTER => QUIET,
        _ => OPEN,
    }
}

/// How long until `pull` is to be read, 0 where it is due; none where it
/// is final. One never read is due, and one merged or closed once more; an
/// open one [`every`] so long; one asked for in vain after a minute; and
/// none before its host's pause ends.
fn until(
    pull: &PullRef,
    kept: &Option<(Snapshot, bool)>,
    asked: &Asked,
    every: i64,
    now: i64,
) -> Option<i64> {
    let asked_for = asked.pulls.contains_key(pull);
    let wait = match kept {
        Some((_, true)) => return None,
        Some((snapshot, _)) if snapshot.state == State::Open && !asked_for => {
            every - (now - snapshot.synced_at)
        }
        _ => 0,
    };
    Some(wait.max(asked.held(pull, now)))
}

/// Which pull requests are due to be read now; with `force`, each that is
/// not final, but for a host's in its pause: that is longer than [`QUIET`],
/// so each is due as it ends.
fn due(
    known: &[(PullRef, Option<(Snapshot, bool)>)],
    asked: &Asked,
    now: i64,
    force: bool,
) -> Vec<PullRef> {
    let every = every(known, now);
    known
        .iter()
        .filter(|(pull, kept)| {
            until(pull, kept, asked, every, now)
                .is_some_and(|wait| wait == 0 || force && asked.pause(pull, now) == 0)
        })
        .map(|(pull, _)| pull.clone())
        .collect()
}

/// When the next read is due; none while nothing is open.
fn next(
    known: &[(PullRef, Option<(Snapshot, bool)>)],
    asked: &Asked,
    now: i64,
) -> Option<Duration> {
    let every = every(known, now);
    known
        .iter()
        .filter_map(|(pull, kept)| until(pull, kept, asked, every, now))
        .min()
        .map(|ms| Duration::from_millis(ms.max(1000) as u64))
}

/// The list: one row a pull request, the most urgent first, landed ones
/// for a day.
pub fn list(
    rows: &[Row],
    known: &HashMap<PullRef, Snapshot>,
    working: &HashSet<String>,
    now: i64,
) -> Listed {
    let mut pulls: Vec<Pull> = Vec::new();
    for pull in unique(rows) {
        let linking: Vec<&Row> = rows.iter().filter(|row| row.pull == pull).collect();
        let owner = owner(&linking).expect("a pull request in the rows has a row");
        let snapshot = known.get(&pull).cloned();
        let need = snapshot.as_ref().map(judge::need);
        // Any Task that links it may wait on it, not its owner alone.
        let auto_fix = linking.iter().any(|row| row.auto_fix);
        let turn = (snapshot.as_ref()).zip(need).map(|(snapshot, need)| {
            judge::turn(need, snapshot, auto_fix, working.contains(&owner.thread))
        });
        if let Some(snapshot) = &snapshot {
            let landed = snapshot.merged_at.or(snapshot.closed_at);
            if snapshot.state != State::Open && landed.is_some_and(|at| now - at > LANDED_FOR) {
                continue;
            }
        }
        pulls.push(Pull {
            url: owner.url.clone(),
            threads: linking.iter().map(|row| row.thread.clone()).collect(),
            owner: owner.thread.clone(),
            by: owner.by,
            auto_fix,
            pull,
            snapshot,
            need,
            turn,
        });
    }
    let rank = |pull: &Pull| {
        let turn = match pull.turn {
            Some(Turn::Person) => 0,
            Some(Turn::Agent) => 1,
            Some(Turn::Waiting) => 2,
            None => 3,
            Some(Turn::Landed) => 4,
        };
        (turn, pull.need.unwrap_or(Need::Closed))
    };
    pulls.sort_by_key(rank);
    Listed {
        pulls,
        missing: None,
        synced_at: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Checks, Counted};

    fn pull(number: u32) -> PullRef {
        PullRef {
            host: "github.com".into(),
            repo: "o/r".into(),
            number,
        }
    }

    fn numbers(due: Vec<PullRef>) -> Vec<u32> {
        due.iter().map(|pull| pull.number).collect()
    }

    /// Watched with no window, it rests until the next read is due (#4765);
    /// with nothing watched, nobody is left to read for.
    #[tokio::test]
    async fn a_watched_pull_request_with_no_follower_lets_the_loop_rest() {
        let (wake, listed) = (Notify::new(), watch::Sender::new(()));
        let soon = Duration::from_millis(100);
        let rests = |watches| tokio::time::timeout(soon, rest(&wake, &listed, watches, None));
        assert!(rests(true).await.is_err(), "it went on without its rest");
        assert_eq!(rests(false).await, Ok(false));
        wake.notify_one();
        assert_eq!(rests(true).await, Ok(true));
    }

    fn read(state: State, synced_at: i64, updated_at: i64) -> Snapshot {
        Snapshot {
            spoke: None,
            state,
            draft: false,
            title: "t".into(),
            head: "h".into(),
            commit: String::new(),
            failed: Vec::new(),
            base: "main".into(),
            checks: Some(Checks::Passing),
            counted: Counted::default(),
            to_come: false,
            end_said: None,
            review: None,
            checks_due: None,
            asked_of_you: false,
            conflicts: false,
            auto_merge: false,
            queued: false,
            left_queue: None,
            additions: 0,
            deletions: 0,
            updated_at,
            merged_at: (state == State::Merged).then_some(updated_at),
            closed_at: None,
            synced_at,
        }
    }

    #[test]
    fn reads_at_t3_code_s_pace() {
        let now = 10 * QUIET_AFTER;
        let busy = now - 1000;
        let known = vec![
            (pull(1), None),
            (pull(2), Some((read(State::Open, now - OPEN, busy), false))),
            (
                pull(3),
                Some((read(State::Open, now - 10_000, busy), false)),
            ),
            (
                pull(4),
                Some((read(State::Merged, now - 10_000, busy), false)),
            ),
            (
                pull(5),
                Some((read(State::Merged, now - 10_000, busy), true)),
            ),
        ];
        let none = Asked::default();
        assert_eq!(numbers(due(&known, &none, now, false)), [1, 2, 4]);
        assert_eq!(numbers(due(&known, &none, now, true)), [1, 2, 3, 4]);
        // Quiet for half an hour: every five minutes.
        let quiet = vec![(
            pull(2),
            Some((read(State::Open, now - OPEN, now - QUIET_AFTER), false)),
        )];
        assert!(due(&quiet, &none, now, false).is_empty());
        assert_eq!(
            next(&quiet, &none, now),
            Some(Duration::from_millis((QUIET - OPEN) as u64))
        );
        // Nothing open: nothing due until something changes.
        let landed = vec![(pull(5), Some((read(State::Merged, now, busy), true)))];
        assert_eq!(next(&landed, &none, now), None);
    }

    /// Asked for with nothing kept, whichever it is, it is asked for again
    /// after a minute and not before, but as it is forced (#4766).
    #[test]
    fn what_was_asked_for_in_vain_is_asked_for_again_after_a_minute() {
        let now = 10 * QUIET_AFTER;
        let quiet = now - QUIET_AFTER;
        let known = vec![
            (pull(1), None),
            (pull(2), Some((read(State::Open, now - OPEN, quiet), false))),
            (
                pull(3),
                Some((read(State::Merged, now - OPEN, quiet), false)),
            ),
            (
                pull(4),
                Some((read(State::Merged, now - OPEN, quiet), true)),
            ),
        ];
        let asked = |at| Asked {
            pulls: (1..=4).map(|n| (pull(n), Ask { asking: 0, at })).collect(),
            ..Asked::default()
        };
        let just = asked(now - 10_000);
        assert!(due(&known, &just, now, false).is_empty());
        assert_eq!(numbers(due(&known, &just, now, true)), [1, 2, 3]);
        let wait = Duration::from_millis(OPEN as u64 - 10_000);
        assert_eq!(next(&known, &just, now), Some(wait));
        let then = asked(now - OPEN);
        assert_eq!(numbers(due(&known, &then, now, false)), [1, 2, 3]);
        // A clock set back holds nothing.
        let later = asked(now + QUIET);
        assert_eq!(numbers(due(&known, &later, now, false)), [1, 2, 3]);
    }

    /// A host that asked for a pause is left alone, by a refresh too, and
    /// no other is; each of its pull requests is due as it ends (#4766).
    #[test]
    fn a_pause_holds_for_the_host_that_asked_for_it() {
        let now = 10 * QUIET_AFTER;
        let elsewhere = PullRef {
            host: "git.example.com".into(),
            ..pull(2)
        };
        let just_read = Some((read(State::Open, now, now), false));
        let known = vec![(pull(1), just_read.clone()), (elsewhere, just_read)];
        let asked = Asked {
            paused: HashMap::from([(pull(1).host, now + PAUSE)]),
            ..Asked::default()
        };
        assert_eq!(numbers(due(&known, &asked, now, true)), [2]);
        let wait = Duration::from_millis(PAUSE as u64);
        assert_eq!(next(&known[..1], &asked, now), Some(wait));
        assert_eq!(numbers(due(&known, &asked, now + PAUSE, false)), [1, 2]);
    }

    /// A refresh asks beside a link that reads: until both ended, the
    /// answer is on its way, whichever failed first (#4766).
    #[test]
    fn it_is_asked_for_until_the_last_who_asks_ended() {
        let asked = watch::Sender::new(Asked::default());
        let now = banda_kernel::now_ms();
        let ask = |force| Asking::new(&asked, vec![pull(1)], now, force);
        let link = ask(false);
        assert!(ask(false).pulls.is_empty());
        let refresh = ask(true);
        drop(link);
        assert!(asked.borrow().on_its_way(&pull(1)));
        refresh.kept(&HashMap::from([(pull(1), read(State::Open, now, now))]));
        assert!(asked.borrow().pulls.is_empty());
        drop(ask(false));
        assert!(!asked.borrow().on_its_way(&pull(1)));
        assert_eq!(asked.borrow().held(&pull(1), now), OPEN);
    }

    #[test]
    fn lists_the_most_urgent_first_and_owned_by_the_thread_that_made_it() {
        let row = |thread: &str, number, by: By| Row {
            thread: thread.into(),
            pull: pull(number),
            url: pull(number).url(),
            by,
            auto_fix: by.made(),
        };
        let rows = vec![
            row("a", 1, By::Agent),
            row("b", 1, By::Person),
            row("b", 2, By::Person),
            row("c", 3, By::Created),
        ];
        let now = 1_000_000_000;
        let mut failing = read(State::Open, now, now);
        failing.checks = Some(Checks::Failing);
        let known = HashMap::from([
            (pull(1), failing.clone()),
            (pull(2), read(State::Open, now, now)),
            (pull(3), read(State::Merged, now, now - 2 * LANDED_FOR)),
        ]);
        let listed = list(&rows, &known, &HashSet::new(), now);
        let numbers: Vec<u32> = listed.pulls.iter().map(|p| p.pull.number).collect();
        // #2 is ready, the Person's; #1 fails, its Agent's; #3 landed long
        // ago.
        assert_eq!(numbers, [2, 1]);
        assert_eq!(listed.pulls[1].owner, "a");
        assert_eq!(task_of(&rows, &pull(1)).as_deref(), Some("a"));
        assert_eq!(task_of(&rows, &pull(2)).as_deref(), Some("b"));
        assert_eq!(task_of(&rows, &pull(9)), None);
        assert_eq!(listed.pulls[1].threads, ["a", "b"]);
        assert_eq!(listed.pulls[1].turn, Some(Turn::Agent));
        assert_eq!(listed.pulls[0].turn, Some(Turn::Person));

        // Read again a minute later with nothing changed, it is the same
        // list to who follows it; with its checks passing, another.
        let again = |checks| {
            let mut read = read(State::Open, now + 60_000, now);
            read.checks = Some(checks);
            let mut known = known.clone();
            known.insert(pull(1), read);
            Listed {
                synced_at: Some(now + 60_000),
                ..list(&rows, &known, &HashSet::new(), now)
            }
        };
        assert!(same(&listed, &again(Checks::Failing)));
        assert!(!same(&listed, &again(Checks::Passing)));
    }
}
