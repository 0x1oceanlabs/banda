//! A pool of Harness processes: one per Project and Harness entry (ADR 0003,
//! decision 6), or per Harness on the machine, keyed by the machine's
//! Project ID; and one more for each GitHub token a Person keeps of their
//! own that its work holds (#2950), so no two Persons' are ever in one
//! process. What a host is, and when it has nothing to do, its client says
//! ([`Host`]).
//!
//! - A host starts when it is first asked for, one start at a time, in
//!   the environment of the Project it is asked for (ADR 0084).
//! - A host that keeps dying starts again after a growing pause.
//! - A host with nothing to do for `idle` is let go, unless what its
//!   process started still serves: a server or a trial an Agent started,
//!   listening, which would stop with it ([`Host::serving`], ADR 0083).
//! - A host is let go when its account changes, and every host of a
//!   Project when the Person's trust in it changes ([`Hosts::let_go`]).
//!   One that was starting then is let go the next time it is asked for,
//!   so letting go never waits on a start (ADR 0040, decision 4).
//! - A host that started without the GitHub token its work gets, as `gh`
//!   signed in later, or with one its Person replaced, goes the next time
//!   it is asked for with nothing to do and nothing serving, so its next
//!   start has it.
//! - A host whose CLI was updated, and that can keep its sessions, is set
//!   aside as it is next asked for: new work gets a new host, and what it
//!   does or serves goes on in it until it ends (#5162). So an update
//!   waits for no other Task, and cuts none off.
//! - A host that holds a GitHub token its Person let go of is given to no
//!   one from then ([`crate::Credentials::let_go`]), and goes once it has
//!   nothing to do, also while something it started serves: that has the
//!   token too. One they keep since has a host of its own.
//! - A host's process runs in its own process group, or its own Job Object
//!   on Windows, which is killed when the host is dropped; an engine that
//!   dies closes the host's stdin, and on Windows ends its Job Object.

use crate::github::Keeping;
use crate::{Failed, Harness};
use banda_kernel::{Environment, ProjectId};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// How long a host may sit with nothing to do.
pub const IDLE: Duration = Duration::from_secs(30 * 60);
/// The pause before a host that died starts again, doubled each time.
const FIRST_PAUSE: Duration = Duration::from_millis(500);
const LONGEST_PAUSE: Duration = Duration::from_secs(30);
/// A host that ran this long before it died starts again at once.
const HEALTHY: Duration = Duration::from_secs(5 * 60);
/// How often idle hosts are looked for, at most.
const LOOK: Duration = Duration::from_secs(60);

/// The Project, the Harness entry, and which Person's own GitHub token the
/// host holds, as they kept it: none for the machine's.
type Key = (ProjectId, String, Option<Keeping>);

/// When a host was last used, and how many hold it busy now: whether it
/// is idle, for [`Host::idle_since`]. Clones share it.
#[derive(Clone, Debug)]
pub struct Activity(Arc<Used>);

#[derive(Debug)]
struct Used {
    /// How many hold the host busy, by whose work it is: `None` for work
    /// of no one in particular.
    holds: Mutex<HashMap<Option<Arc<str>>, usize>>,
    last: Mutex<Instant>,
}

/// While it lives, its host is busy, so not let go as idle.
pub struct Held(Activity, Option<Arc<str>>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.touch();
        let mut holds = self.0.0.holds.lock().unwrap();
        if let Some(count) = holds.get_mut(&self.1) {
            *count -= 1;
            if *count == 0 {
                holds.remove(&self.1);
            }
        }
    }
}

impl Activity {
    /// Keeps the host busy while the guard lives.
    pub fn hold(&self) -> Held {
        self.hold_for(None)
    }

    /// Keeps the host busy for `whose` work while the guard lives: `None`
    /// for work of no one in particular.
    pub fn hold_for(&self, whose: Option<&str>) -> Held {
        let whose: Option<Arc<str>> = whose.map(Into::into);
        let mut holds = self.0.holds.lock().unwrap();
        *holds.entry(whose.clone()).or_default() += 1;
        Held(self.clone(), whose)
    }

    /// Whether someone holds the host busy for work that is not `whose`'s;
    /// with no `whose`, for any work.
    pub fn held_besides(&self, whose: Option<&str>) -> bool {
        let holds = self.0.holds.lock().unwrap();
        holds
            .keys()
            .any(|held| whose.is_none() || held.as_deref() != whose)
    }

    /// Whether someone holds the host busy for `whose` work.
    pub fn held_for(&self, whose: &str) -> bool {
        let holds = self.0.holds.lock().unwrap();
        holds.keys().any(|held| held.as_deref() == Some(whose))
    }

    /// Marks the host as just used.
    pub fn touch(&self) {
        *self.0.last.lock().unwrap() = Instant::now();
    }

    /// Since when it has been used, or `None` while it is held.
    pub fn idle_since(&self) -> Option<Instant> {
        (!self.held_besides(None)).then(|| *self.0.last.lock().unwrap())
    }
}

/// Just used, and held by no one.
impl Default for Activity {
    fn default() -> Self {
        Activity(Arc::new(Used {
            holds: Mutex::default(),
            last: Mutex::new(Instant::now()),
        }))
    }
}

/// A Harness process as its client holds it.
pub trait Host: Send + Sync + Sized + 'static {
    /// Starts `harness` in `environment`.
    fn start(
        environment: Arc<dyn Environment>,
        harness: &Harness,
    ) -> impl Future<Output = Result<Arc<Self>, Failed>> + Send;
    /// Whether the process still answers.
    fn alive(&self) -> bool;
    /// Since when it has had nothing to do, or `None` while it has.
    fn idle_since(&self) -> Option<Instant>;
    /// Whether what its process started still serves, listening: a host
    /// that serves is not idle, so what it started goes on.
    fn serving(&self) -> bool {
        false
    }
    /// Whether this host can pick up an updated CLI and keep its sessions.
    fn cli_changed(&self, _harness: &Harness) -> impl Future<Output = bool> + Send {
        std::future::ready(false)
    }
}

pub struct Hosts<H> {
    idle: Duration,
    slots: Mutex<HashMap<Key, Arc<Entry<H>>>>,
    sweeping: std::sync::Once,
}

/// A Project's place for one Harness's host.
struct Entry<H> {
    /// Its account changed since its host started: set without waiting
    /// for the slot, which a start holds.
    stale: AtomicBool,
    slot: tokio::sync::Mutex<Slot<H>>,
}

impl<H> Default for Entry<H> {
    fn default() -> Self {
        Entry {
            stale: AtomicBool::new(false),
            slot: tokio::sync::Mutex::default(),
        }
    }
}

struct Slot<H> {
    host: Option<Arc<H>>,
    /// The hosts before it, set aside for a CLI update while they had work
    /// or served: each goes once it has neither.
    aside: Vec<Arc<H>>,
    /// The entry the host started from: a changed entry starts a new host.
    harness: Option<Harness>,
    started: Option<Instant>,
    /// Deaths in a row, each soon after its start.
    deaths: u32,
}

impl<H> Default for Slot<H> {
    fn default() -> Self {
        Slot {
            host: None,
            aside: Vec::new(),
            harness: None,
            started: None,
            deaths: 0,
        }
    }
}

impl<H> Slot<H> {
    /// Lets go of its hosts on purpose: no crash to count.
    fn let_go(&mut self) {
        self.replace();
        self.aside.clear();
    }

    /// Lets go of its host alone, on purpose too.
    fn replace(&mut self) {
        self.host = None;
        self.deaths = 0;
    }

    /// Its hosts that still answer, those set aside after its own.
    fn live(&self) -> impl Iterator<Item = &Arc<H>>
    where
        H: Host,
    {
        (self.host.iter().chain(&self.aside)).filter(|host| host.alive())
    }

    /// Sets its host aside, as another takes its place, and lets go of it
    /// at once if it has nothing to do.
    fn set_aside(&mut self)
    where
        H: Host,
    {
        self.aside.extend(self.host.take());
        self.deaths = 0;
        self.release_aside(false);
    }

    /// Lets go of each host set aside that died, or that has nothing to do
    /// and, unless its token is `forgotten`, serves nothing.
    fn release_aside(&mut self, forgotten: bool)
    where
        H: Host,
    {
        // A caller may have got the host but not held its activity yet.
        self.aside.retain(|host| {
            let busy = Arc::strong_count(host) > 1 || host.idle_since().is_none();
            host.alive() && (busy || (!forgotten && host.serving()))
        });
    }

    fn died(&mut self) {
        let healthy = self.started.is_some_and(|at| at.elapsed() >= HEALTHY);
        self.deaths = if healthy { 0 } else { self.deaths + 1 };
        self.host = None;
    }
}

/// The pause before the next start after `deaths` deaths in a row.
fn pause(deaths: u32) -> Option<Duration> {
    let doublings = deaths.checked_sub(1)?;
    let pause = FIRST_PAUSE.saturating_mul(2u32.saturating_pow(doublings.min(16)));
    Some(pause.min(LONGEST_PAUSE))
}

impl<H: Host> Hosts<H> {
    pub fn new(idle: Duration) -> Arc<Hosts<H>> {
        Arc::new(Hosts {
            idle,
            slots: Mutex::default(),
            sweeping: std::sync::Once::new(),
        })
    }

    /// The host for `harness` in `project` that holds the token its
    /// `credentials` are, started in `environment`, the Project's, if it is
    /// not running.
    pub async fn get(
        self: &Arc<Self>,
        project: ProjectId,
        environment: Arc<dyn Environment>,
        harness: &Harness,
    ) -> Result<Arc<H>, Failed> {
        self.sweeping.call_once(|| {
            tokio::spawn(sweep(Arc::downgrade(self), self.idle));
        });
        let kept = || match harness.credentials.let_go() {
            true => Err(Failed::Lasting(crate::github::UNREAD.to_owned())),
            false => Ok(()),
        };
        kept()?;
        let entry = self
            .slots
            .lock()
            .unwrap()
            .entry((
                project,
                harness.id.clone(),
                harness.credentials.kept.clone(),
            ))
            .or_default()
            .clone();
        let mut slot = entry.slot.lock().await;
        // Taken before the start: a change during it marks it again.
        let stale = entry.stale.swap(false, Ordering::SeqCst);
        let current = !stale && slot.harness.as_ref() == Some(harness);
        if !current {
            slot.aside.clear();
        }
        if let Some(host) = &slot.host {
            let had = slot.harness.as_ref();
            let late = had.is_some_and(|had| had.credentials.lacks_what(&harness.credentials));
            let replace = late && host.idle_since().is_some() && !host.serving();
            let stays = host.alive() && current && !replace;
            if stays && !host.cli_changed(harness).await {
                return Ok(host.clone());
            }
            if stays {
                slot.set_aside();
            } else if host.alive() {
                slot.replace();
            } else {
                slot.died();
            }
        }
        if let Some(pause) = pause(slot.deaths) {
            tokio::time::sleep(pause).await;
        }
        // A Codex account's home shares its Harness's sessions (ADR 0078,
        // decision 3); one that cannot starts with its own.
        if let Err(error) = harness.make_shadow().await {
            tracing::warn!(%error, harness = %harness.id, "an account's home does not shadow its Harness's");
        }
        // Its Person may have let go of the token while this waited.
        kept()?;
        match H::start(environment, harness).await {
            Ok(host) => {
                slot.host = Some(host.clone());
                slot.harness = Some(harness.clone());
                slot.started = Some(Instant::now());
                Ok(host)
            }
            Err(error) => {
                slot.deaths += 1;
                slot.started = None;
                Err(error)
            }
        }
    }

    /// The hosts that run of `harness` as it is, in `project` with the token
    /// its `credentials` are, those set aside for a CLI update too: work may
    /// go on in each.
    pub async fn at_work_of(&self, project: ProjectId, harness: &Harness) -> Vec<Arc<H>> {
        let key = (
            project,
            harness.id.clone(),
            harness.credentials.kept.clone(),
        );
        let entry = self.slots.lock().unwrap().get(&key).cloned();
        let Some(entry) = entry.filter(|_| !harness.credentials.let_go()) else {
            return Vec::new();
        };
        let slot = entry.slot.lock().await;
        if entry.stale.load(Ordering::SeqCst) || slot.harness.as_ref() != Some(harness) {
            return Vec::new();
        }
        slot.live().cloned().collect()
    }

    /// Lets go of each host of the Harness entry `harness` in `project`, as
    /// its account changed; with no entry, of every host of `project`, as
    /// whether the Person trusts it changed (ADR 0083, decision 5). It
    /// waits for none: a host that is starting is let go the next time it
    /// is asked for. Who holds a host keeps it until they drop it.
    pub fn let_go(&self, project: ProjectId, harness: Option<&str>) {
        let slots = self.slots.lock().unwrap();
        for ((of, id, _), entry) in slots.iter() {
            if *of == project && harness.is_none_or(|harness| harness == id) {
                Self::stale(entry);
            }
        }
    }

    fn stale(entry: &Arc<Entry<H>>) {
        entry.stale.store(true, Ordering::SeqCst);
        if let Ok(mut slot) = entry.slot.try_lock() {
            slot.let_go();
        }
    }

    /// Lets go of each host of the Harness entry `harness` in `project` that
    /// is alive and `test` holds for, waiting only for their slots. A host
    /// that died is left for its next start to count.
    pub async fn let_go_if(&self, project: ProjectId, harness: &str, test: impl Fn(&H) -> bool) {
        let entries: Vec<_> = (self.slots.lock().unwrap().iter())
            .filter(|((of, id, _), _)| *of == project && id == harness)
            .map(|(_, entry)| entry.clone())
            .collect();
        for entry in entries {
            let mut slot = entry.slot.lock().await;
            let goes = |host: &Arc<H>| host.alive() && test(host);
            slot.aside.retain(|host| !goes(host));
            if slot.host.as_ref().is_some_and(goes) {
                slot.replace();
            }
        }
    }

    /// The hosts that run for `project` now, by their Harness entry: none
    /// is started.
    pub async fn running(&self, project: ProjectId) -> Vec<(String, Arc<H>)> {
        let entries: Vec<_> = (self.slots.lock().unwrap().iter())
            .filter(|((of, ..), _)| *of == project)
            .map(|((_, harness, _), entry)| (harness.clone(), entry.clone()))
            .collect();
        let mut running = Vec::new();
        for (harness, entry) in entries {
            let slot = entry.slot.lock().await;
            running.extend(slot.live().map(|host| (harness.clone(), host.clone())));
        }
        running
    }

    /// Forgets every host of `project`, as the Project is removed, and answers
    /// them, so what they run can be stopped.
    pub async fn forget(&self, project: ProjectId) -> Vec<Arc<H>> {
        let entries: Vec<_> = (self.slots.lock().unwrap())
            .extract_if(|(of, ..), _| *of == project)
            .map(|(_, entry)| entry)
            .collect();
        let mut hosts = Vec::new();
        for entry in entries {
            let mut slot = entry.slot.lock().await;
            hosts.extend(slot.host.take());
            hosts.append(&mut slot.aside);
        }
        hosts
    }

    /// Lets go of every host that has had nothing to do for `idle`, of each
    /// set aside with nothing to do, and of each with nothing to do whose
    /// Person let go of the token it holds.
    fn release_idle(&self) {
        let entries: Vec<_> = (self.slots.lock().unwrap().iter())
            .map(|(key, entry)| (key.clone(), entry.clone()))
            .collect();
        for (key, entry) in entries {
            // A host that is starting is not idle.
            let Ok(mut slot) = entry.slot.try_lock() else {
                continue;
            };
            let forgotten = (key.2.as_ref()).is_some_and(Keeping::let_go);
            let idle = slot.host.as_ref().is_some_and(|host| {
                host.idle_since().is_some_and(|since| {
                    forgotten || (since.elapsed() >= self.idle && !host.serving())
                })
            });
            if idle {
                slot.replace();
            }
            slot.release_aside(forgotten);
            // No one asks for it again: a token kept since is another's.
            if forgotten && slot.host.is_none() && slot.aside.is_empty() {
                self.slots.lock().unwrap().remove(&key);
            }
        }
    }
}

async fn sweep<H: Host>(hosts: Weak<Hosts<H>>, idle: Duration) {
    let every = (idle / 4).clamp(Duration::from_millis(10), LOOK);
    loop {
        tokio::time::sleep(every).await;
        let Some(hosts) = hosts.upgrade() else {
            return;
        };
        hosts.release_idle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::PersonId;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn a_host_that_keeps_dying_waits_longer_each_time() {
        assert_eq!(pause(0), None);
        assert_eq!(pause(1), Some(Duration::from_millis(500)));
        assert_eq!(pause(2), Some(Duration::from_secs(1)));
        assert_eq!(pause(4), Some(Duration::from_secs(4)));
        assert_eq!(pause(40), Some(LONGEST_PAUSE));
    }

    /// The environment these hosts are handed: they start nothing in it.
    fn here() -> Arc<dyn Environment> {
        Arc::new(banda_environments::Local)
    }

    /// A host that counts its starts, each held until `GO` lets it on.
    struct Counted(usize);

    static STARTS: AtomicUsize = AtomicUsize::new(0);
    static GO: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(0);

    impl Host for Counted {
        async fn start(_: Arc<dyn Environment>, _: &Harness) -> Result<Arc<Self>, Failed> {
            GO.acquire().await.unwrap().forget();
            Ok(Arc::new(Counted(STARTS.fetch_add(1, Ordering::SeqCst) + 1)))
        }

        fn alive(&self) -> bool {
            true
        }

        fn idle_since(&self) -> Option<Instant> {
            None
        }
    }

    #[tokio::test]
    async fn an_account_changed_while_a_host_starts_starts_it_again_when_next_asked() {
        let hosts = Hosts::<Counted>::new(Duration::from_secs(60));
        let known = crate::Harnesses::known();
        let (project, harness) = (ProjectId::new(), known.find(&known.views()[0].id).unwrap());
        let starting = tokio::spawn({
            let (hosts, harness) = (hosts.clone(), harness.clone());
            async move { hosts.get(project, here(), &harness).await.unwrap().0 }
        });
        // Its start holds the slot: letting go does not wait for it.
        while hosts.slots.lock().unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
        hosts.let_go(project, Some(&harness.id));
        GO.add_permits(1);
        assert_eq!(starting.await.unwrap(), 1);
        GO.add_permits(1);
        let again = hosts.get(project, here(), &harness).await.unwrap();
        assert_eq!(again.0, 2, "it read the account before it changed");
        assert_eq!(
            hosts.get(project, here(), &harness).await.unwrap().0,
            2,
            "then it stays"
        );
    }

    /// A host that counts its starts, as many as asked, and lives on.
    struct Kept(usize);

    static KEPT: AtomicUsize = AtomicUsize::new(0);

    impl Host for Kept {
        async fn start(_: Arc<dyn Environment>, _: &Harness) -> Result<Arc<Self>, Failed> {
            Ok(Arc::new(Kept(KEPT.fetch_add(1, Ordering::SeqCst) + 1)))
        }

        fn alive(&self) -> bool {
            true
        }

        fn idle_since(&self) -> Option<Instant> {
            None
        }
    }

    /// Where Persons keep GitHub tokens of their own.
    struct Own {
        _root: tempfile::TempDir,
        secrets: crate::accounts::secrets::Secrets,
        known: crate::Harnesses,
        /// An entry with the machine's token.
        machines: Harness,
    }

    impl Own {
        fn new() -> Own {
            let root = tempfile::tempdir().unwrap();
            let folder = root.path().join("secrets");
            let secrets =
                crate::accounts::secrets::Secrets::with_keyring("banda-test", folder, None);
            let known = crate::Harnesses::known();
            known.secrets_in(secrets.clone());
            let machines = known.find(&known.views()[0].id).unwrap();
            Own {
                _root: root,
                secrets,
                known,
                machines,
            }
        }

        /// The entry for work of `person`, who keeps `token` from now.
        async fn with(&self, person: PersonId, token: &str) -> Harness {
            (crate::github::keep_own(&self.secrets, person, token).await).unwrap();
            let mut harness = self.machines.clone();
            let theirs = crate::github::credentials(&self.known, true, Some(person));
            harness.credentials = theirs.await.unwrap();
            harness
        }

        async fn forget(&self, person: PersonId) {
            (crate::github::forget_own(&self.secrets, person).await).unwrap();
        }
    }

    /// Two Persons' own GitHub tokens, and the machine's, are never in one
    /// host; one token's work shares one. What lets the entry's hosts go
    /// lets all of them go.
    #[tokio::test]
    async fn each_token_has_a_host_of_its_own() {
        let hosts = Hosts::<Kept>::new(Duration::from_secs(60));
        let (project, own) = (ProjectId::new(), Own::new());
        let harness = own.machines.clone();
        let ann = own.with(PersonId::new(), "ghp_ann").await;
        let bob = own.with(PersonId::new(), "ghp_bob").await;
        let entries = [&ann, &bob, &harness];
        let ask = async || {
            let mut got = Vec::new();
            for entry in entries {
                got.push(hosts.get(project, here(), entry).await.unwrap().0);
            }
            got
        };
        let first = ask().await;
        assert!(first[0] != first[1] && first[1] != first[2] && first[0] != first[2]);
        assert_eq!(ask().await, first, "one token's work shares its host");
        assert_eq!(hosts.running(project).await.len(), 3);

        hosts.let_go(project, Some(&harness.id));
        let second = ask().await;
        assert!(second.iter().all(|host| !first.contains(host)));
        hosts.let_go_if(project, &harness.id, |_| true).await;
        assert!(ask().await.iter().all(|host| !second.contains(host)));
        assert_eq!(hosts.forget(project).await.len(), 3);
    }

    #[tokio::test]
    async fn a_host_is_let_go_only_as_its_test_says() {
        let hosts = Hosts::<Kept>::new(Duration::from_secs(60));
        let known = crate::Harnesses::known();
        let (project, harness) = (ProjectId::new(), known.find(&known.views()[0].id).unwrap());
        hosts.let_go_if(project, &harness.id, |_| true).await;
        let first = hosts.get(project, here(), &harness).await.unwrap().0;

        hosts
            .let_go_if(project, &harness.id, |host| host.0 != first)
            .await;
        let same = hosts.get(project, here(), &harness).await.unwrap().0;
        assert_eq!(same, first, "kept, as its test refused");

        hosts
            .let_go_if(project, &harness.id, |host| host.0 == first)
            .await;
        let again = hosts.get(project, here(), &harness).await.unwrap().0;
        assert!(again > first, "let go as its test said");
    }

    #[test]
    fn a_hold_says_whose_work_it_is() {
        let activity = Activity::default();
        let mine = activity.hold_for(Some("mine"));
        assert!(!activity.held_besides(Some("mine")));
        assert!(activity.held_besides(Some("theirs")));
        let none = activity.hold();
        let besides = activity.held_besides(Some("mine"));
        assert!(besides, "work of no one in particular");
        drop((mine, none));
        assert!(!activity.held_besides(Some("theirs")));
        assert!(activity.idle_since().is_some());
    }

    #[tokio::test]
    async fn a_project_whose_trust_changed_lets_go_of_every_host_and_only_its_own() {
        let hosts = Hosts::<Kept>::new(Duration::from_secs(60));
        let known = crate::Harnesses::known();
        let entries: Vec<_> = (known.views().iter())
            .map(|view| known.find(&view.id).unwrap())
            .collect();
        let (project, other) = (ProjectId::new(), ProjectId::new());
        let mut first = Vec::new();
        for harness in &entries {
            first.push(hosts.get(project, here(), harness).await.unwrap().0);
        }
        let theirs = hosts.get(other, here(), &entries[0]).await.unwrap().0;

        hosts.let_go(project, None);
        assert!(hosts.running(project).await.is_empty(), "let go at once");
        for (harness, before) in entries.iter().zip(first) {
            let again = hosts.get(project, here(), harness).await.unwrap().0;
            assert!(again > before, "{} starts again", harness.id);
        }
        let kept = hosts.get(other, here(), &entries[0]).await.unwrap().0;
        assert_eq!(kept, theirs, "another Project's host stays");

        // Started for the other trust, a host is another entry, which a
        // Project's next turn starts afresh even unheard.
        let data = std::path::Path::new("/state/projects/p");
        let shells = Default::default();
        let (work, holes) = (std::path::Path::new("/work"), banda_kernel::Holes::default);
        let trusted =
            entries[0].launch(crate::list::at(project, data, work, holes(), &shells, true));
        let not = entries[0].launch(crate::list::at(
            project,
            data,
            work,
            holes(),
            &shells,
            false,
        ));
        let before = hosts.get(project, here(), &trusted).await.unwrap().0;
        let after = hosts.get(project, here(), &not).await.unwrap().0;
        assert!(after > before);
    }

    /// A host that counts its starts, held while `HELD` says so.
    struct Quiet(usize);

    static QUIET: AtomicUsize = AtomicUsize::new(0);
    static HELD: AtomicBool = AtomicBool::new(true);

    impl Host for Quiet {
        async fn start(_: Arc<dyn Environment>, _: &Harness) -> Result<Arc<Self>, Failed> {
            Ok(Arc::new(Quiet(QUIET.fetch_add(1, Ordering::SeqCst) + 1)))
        }

        fn alive(&self) -> bool {
            true
        }

        fn idle_since(&self) -> Option<Instant> {
            (!HELD.load(Ordering::SeqCst)).then(Instant::now)
        }
    }

    /// A host with nothing to do, whose process started a server.
    struct Serving(AtomicBool);

    impl Host for Serving {
        async fn start(_: Arc<dyn Environment>, _: &Harness) -> Result<Arc<Self>, Failed> {
            Ok(Arc::new(Serving(AtomicBool::new(false))))
        }

        fn alive(&self) -> bool {
            true
        }

        fn idle_since(&self) -> Option<Instant> {
            (!self.0.load(Ordering::SeqCst)).then(Instant::now)
        }

        fn serving(&self) -> bool {
            true
        }
    }

    /// A host that holds a Person's own GitHub token goes once they let go
    /// of it and it has nothing to do, though what it started serves; one
    /// with the machine's stays.
    #[tokio::test]
    async fn a_host_goes_with_the_token_its_person_let_go_of() {
        let (own, ann) = (Own::new(), PersonId::new());
        let anns = own.with(ann, "ghp_ann").await;
        let hosts = Hosts::<Serving>::new(Duration::from_secs(60));
        let project = ProjectId::new();
        hosts.get(project, here(), &own.machines).await.unwrap();
        let held = hosts.get(project, here(), &anns).await.unwrap();
        hosts.release_idle();
        assert_eq!(hosts.running(project).await.len(), 2, "she keeps it");
        held.0.store(true, Ordering::SeqCst);
        own.forget(ann).await;
        hosts.release_idle();
        assert_eq!(hosts.running(project).await.len(), 2, "at work with it");
        held.0.store(false, Ordering::SeqCst);
        hosts.release_idle();
        assert_eq!(hosts.running(project).await.len(), 1);
        assert_eq!(hosts.slots.lock().unwrap().len(), 1, "its place too");

        // Nor is one given to work that asked for it before, and one kept
        // since has a host of its own, though the one before is at work.
        assert!(hosts.get(project, here(), &anns).await.is_err());
        let keeps = async |token| {
            let anns = own.with(ann, token).await;
            hosts.get(project, here(), &anns).await.unwrap()
        };
        let one = keeps("ghp_one").await;
        one.0.store(true, Ordering::SeqCst);
        assert!(Arc::ptr_eq(&one, &keeps("ghp_replaced").await), "serving");
        own.forget(ann).await;
        assert!(!Arc::ptr_eq(&one, &keeps("ghp_two").await));
        assert_eq!(hosts.running(project).await.len(), 3, "it ends its work");
    }

    #[tokio::test]
    async fn a_host_that_started_without_its_token_goes_once_it_is_quiet() {
        let hosts = Hosts::<Quiet>::new(Duration::from_secs(60));
        let known = crate::Harnesses::known();
        let without = known.find(&known.views()[0].id).unwrap();
        let mut with = without.clone();
        with.credentials
            .set
            .insert("GH_TOKEN".to_owned(), "t".to_owned());
        let project = ProjectId::new();
        let first = hosts.get(project, here(), &without).await.unwrap().0;
        // Busy: it stays, as the token is no reason to stop a turn.
        let busy = hosts.get(project, here(), &with).await.unwrap().0;
        assert_eq!(busy, first);
        HELD.store(false, Ordering::SeqCst);
        let quiet = hosts.get(project, here(), &with).await.unwrap().0;
        assert!(quiet > first, "it starts again, with the token");
        // With it, a token read again is no reason to go.
        let mut other = with.clone();
        other
            .credentials
            .set
            .insert("GH_TOKEN".to_owned(), "u".to_owned());
        assert_eq!(hosts.get(project, here(), &other).await.unwrap().0, quiet);
        assert_eq!(hosts.get(project, here(), &without).await.unwrap().0, quiet);

        // A Person's own is another once they replaced it.
        let (own, ann) = (Own::new(), PersonId::new());
        let with = own.with(ann, "t").await;
        let anns = hosts.get(project, here(), &with).await.unwrap().0;
        assert_eq!(hosts.get(project, here(), &with).await.unwrap().0, anns);
        let other = own.with(ann, "u").await;
        assert!(hosts.get(project, here(), &other).await.unwrap().0 > anns);
    }

    /// A host at work while `busy`, whose CLI was updated once `old`.
    struct Updated {
        busy: AtomicBool,
        old: AtomicBool,
    }

    impl Host for Updated {
        async fn start(_: Arc<dyn Environment>, _: &Harness) -> Result<Arc<Self>, Failed> {
            Ok(Arc::new(Updated {
                busy: AtomicBool::new(true),
                old: AtomicBool::new(false),
            }))
        }

        fn alive(&self) -> bool {
            true
        }

        fn idle_since(&self) -> Option<Instant> {
            (!self.busy.load(Ordering::SeqCst)).then(Instant::now)
        }

        async fn cli_changed(&self, _: &Harness) -> bool {
            self.old.load(Ordering::SeqCst)
        }
    }

    /// An updated CLI's host at work is set aside for a new one, runs on
    /// beside it, and goes once it has nothing to do; one with nothing to
    /// do goes at once, and trust that changed lets go of them all (#5162).
    #[tokio::test]
    async fn an_updated_host_at_work_is_set_aside_until_it_is_quiet() {
        let hosts = Hosts::<Updated>::new(Duration::from_secs(60));
        let known = crate::Harnesses::known();
        let (project, harness) = (ProjectId::new(), known.find(&known.views()[0].id).unwrap());
        let get = async || hosts.get(project, here(), &harness).await.unwrap();
        let first = get().await;
        assert!(Arc::ptr_eq(&first, &get().await));
        first.old.store(true, Ordering::SeqCst);
        let second = get().await;
        assert!(!Arc::ptr_eq(&first, &second));
        assert!(Arc::ptr_eq(&second, &get().await), "one replacement");
        assert_eq!(hosts.running(project).await.len(), 2);
        let both = hosts.at_work_of(project, &harness).await;
        assert!(both.len() == 2 && Arc::ptr_eq(&both[1], &first));
        drop(both);
        let mut edited = harness.clone();
        edited.args.push("--other".to_owned());
        assert!(hosts.at_work_of(project, &edited).await.is_empty());

        let first = {
            let weak = Arc::downgrade(&first);
            drop(first);
            weak
        };
        hosts.release_idle();
        first
            .upgrade()
            .expect("at work")
            .busy
            .store(false, Ordering::SeqCst);
        hosts.release_idle();
        assert!(first.upgrade().is_none(), "it had nothing to do");

        second.old.store(true, Ordering::SeqCst);
        let third = get().await;
        hosts.let_go(project, None);
        assert!(hosts.running(project).await.is_empty());
        third.busy.store(false, Ordering::SeqCst);
        drop(third);
        let quiet = get().await;
        quiet.busy.store(false, Ordering::SeqCst);
        quiet.old.store(true, Ordering::SeqCst);
        drop(quiet);
        get().await;
        assert_eq!(hosts.running(project).await.len(), 1, "gone at once");
    }

    #[test]
    fn a_host_that_ran_long_before_it_died_starts_at_once() {
        let mut slot = Slot::<()> {
            started: Some(Instant::now() - HEALTHY),
            deaths: 3,
            ..Slot::default()
        };
        slot.died();
        assert_eq!(slot.deaths, 0);
        slot.started = Some(Instant::now());
        slot.died();
        assert_eq!(slot.deaths, 1);
    }
}
