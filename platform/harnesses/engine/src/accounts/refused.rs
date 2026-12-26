//! What the turns on an Account say of its limits (#5566): a turn its
//! Harness refused for a usage limit says that the Account is out, also
//! while its limits are not known. Where a new Task starts goes by it
//! ([`super::starts`]) till something that began after the refusal shows
//! room, its time comes, or its sign-in is another. In memory alone: after
//! a restart one more refused turn says it again.

use super::sign_ins::{self, Whose};
use crate::Harnesses;
use crate::hosts::Held;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::Instant;

/// How long a refusal that says no time holds, as Codex's: an Account whose
/// limits are never read comes back by it alone.
const UNTIMED: Duration = Duration::from_secs(15 * 60);

/// Shared by the turns, which say it, the limits' reads, which do too, and
/// who asks where a new Task starts.
#[derive(Clone, Debug, Default)]
pub(crate) struct Refusals(Arc<Kept>);

#[derive(Debug, Default)]
struct Kept {
    entries: Mutex<HashMap<String, Entry>>,
    /// The entries of which another thing is known now, not yet said.
    news: Mutex<HashSet<String>>,
    told: Notify,
}

/// What is known of one entry of the list.
#[derive(Debug, Default)]
struct Entry {
    /// How often it was signed in or out through Banda: what began before
    /// says nothing of the sign-in there is.
    signed: u64,
    refused: Option<Refused>,
    /// When the latest of what showed that it has room began, and whose
    /// sign-in had it: a turn that went through, or a read of its limits.
    room: Option<(Instant, Option<Whose>)>,
}

#[derive(Clone, Debug)]
struct Refused {
    at: Instant,
    /// When it may be used again, in ms since the epoch, if its Harness
    /// said.
    until: Option<i64>,
    /// Whose sign-in it was, by its folder.
    whose: Option<Whose>,
}

impl Refused {
    fn holds(&self) -> bool {
        match self.until {
            Some(until) => banda_kernel::now_ms() < until,
            None => self.at.elapsed() < UNTIMED,
        }
    }

    /// Whether `room` that an entry of its subscription showed ends it.
    fn ended_by(&self, (began, whose): &(Instant, Option<Whose>)) -> bool {
        self.at <= *began && Whose::same(&self.whose, whose)
    }
}

impl Refusals {
    /// Entry `id` was signed in or out through Banda, or has another key:
    /// what was said of it before says nothing now.
    pub(super) fn forget(&self, id: &str) {
        let mut entries = self.0.entries.lock().unwrap();
        let entry = entries.entry(id.to_owned()).or_default();
        entry.signed += 1;
        entry.room = None;
        let ends = entry.refused.take().is_some();
        drop(entries);
        if ends {
            self.tell(id);
        }
    }

    /// Whether entry `id` was refused after `since`: its limits are to be
    /// read anew.
    pub(crate) fn since(&self, id: &str, since: Option<std::time::Instant>) -> bool {
        let entries = self.0.entries.lock().unwrap();
        let refused = entries.get(id).and_then(|entry| entry.refused.as_ref());
        refused.is_some_and(|one| one.holds() && since.is_none_or(|at| one.at.into_std() > at))
    }

    /// Whether the entries of `one`, those of one subscription, are out by
    /// what their turns said, and until when if that is known; `whose` says
    /// whom an entry's folder names now.
    pub(super) fn out(
        &self,
        one: &[&str],
        whose: impl Fn(&str) -> Option<Whose>,
    ) -> Option<Option<i64>> {
        let refused: Vec<_> = {
            let mut entries = self.0.entries.lock().unwrap();
            let rooms = one.iter().filter_map(|id| entries.get(*id)?.room.clone());
            let rooms: Vec<_> = rooms.collect();
            let mut refused = Vec::new();
            for id in one {
                let Some(entry) = entries.get_mut(*id) else {
                    continue;
                };
                // Room of any of them ends it for good, also where that one
                // is signed in to another subscription later.
                (entry.refused)
                    .take_if(|one| !one.holds() || rooms.iter().any(|room| one.ended_by(room)));
                refused.extend(entry.refused.clone().map(|refused| (*id, refused)));
            }
            refused
        };
        // Its folder is read with no lock held.
        (refused.into_iter())
            .filter(|(id, refused)| Whose::same(&refused.whose, &whose(id)))
            .map(|(_, refused)| refused.until)
            .max()
    }

    fn tell(&self, id: &str) {
        self.0.news.lock().unwrap().insert(id.to_owned());
        self.0.told.notify_one();
    }

    /// Returns the entries of which another thing is known, once there are
    /// any.
    pub(crate) async fn news(&self) -> HashSet<String> {
        loop {
            let news = std::mem::take(&mut *self.0.news.lock().unwrap());
            if !news.is_empty() {
                return news;
            }
            self.0.told.notified().await;
        }
    }
}

/// A turn on an entry, or a read of its limits, from when it began: how it
/// went says nothing of a sign-in that came since.
pub(crate) struct Began {
    harnesses: Harnesses,
    id: String,
    at: Instant,
    signed: u64,
    whose: Option<Whose>,
}

impl Began {
    pub(crate) fn now(harnesses: &Harnesses, id: &str) -> Began {
        let refusals = harnesses.refusals();
        let entries = refusals.0.entries.lock().unwrap();
        let signed = entries.get(id).map_or(0, |entry| entry.signed);
        drop(entries);
        Began {
            harnesses: harnesses.clone(),
            id: id.to_owned(),
            at: Instant::now(),
            signed,
            whose: whose(harnesses, id),
        }
    }

    /// Changes what is known of its entry, with whom its folder names, and
    /// says so where `change` asks it, unless the entry's sign-in is another
    /// than it began under.
    fn say(&self, change: impl FnOnce(&mut HashMap<String, Entry>, Option<Whose>) -> bool) {
        let whose = whose(&self.harnesses, &self.id);
        if !Whose::same(&self.whose, &whose) {
            return;
        }
        let refusals = self.harnesses.refusals();
        let mut entries = refusals.0.entries.lock().unwrap();
        let signed = entries.entry(self.id.clone()).or_default().signed;
        let news = signed == self.signed && change(&mut entries, whose.or(self.whose.clone()));
        drop(entries);
        if news {
            refusals.tell(&self.id);
        }
    }

    /// It was refused for the entry's limit, till `until` if that is said.
    fn refused(&self, until: Option<i64>) {
        // One that passed already is of another clock than this one's.
        let until = until.filter(|at| *at > banda_kernel::now_ms());
        self.say(|entries, whose| {
            let entry = entries.entry(self.id.clone()).or_default();
            let before =
                (entry.refused.take()).filter(|one| one.holds() && Whose::same(&one.whose, &whose));
            entry.refused = Some(Refused {
                at: Instant::now(),
                until: until.or(before.and_then(|one| one.until)),
                whose,
            });
            true
        });
    }

    /// It showed that the entry had room as it began.
    pub(crate) fn room(&self) {
        self.say(|entries, whose| {
            let entry = entries.entry(self.id.clone()).or_default();
            let room = (self.at, whose);
            let own = (entry.refused).take_if(|one| one.ended_by(&room));
            let before = entry.room.as_ref().map(|(at, _)| *at);
            if before.is_none_or(|before| before < self.at) {
                entry.room = Some(room.clone());
            }
            // It may be of the subscription of another entry too, whose
            // refusal it then ends: said once for each.
            let ends = |one: &Refused| {
                one.holds() && one.ended_by(&room) && before.is_none_or(|before| before < one.at)
            };
            own.as_ref().is_some_and(Refused::holds)
                || (entries.values().filter_map(|entry| entry.refused.as_ref())).any(ends)
        });
    }
}

/// While it lives, an entry's Agents work ([`Harnesses::at_work`]). The
/// turn that holds it says how it went.
pub struct AtWork {
    _held: Held,
    began: Began,
}

impl AtWork {
    pub(crate) fn new(harnesses: &Harnesses, id: &str, held: Held) -> AtWork {
        AtWork {
            _held: held,
            began: Began::now(harnesses, id),
        }
    }

    /// Its Harness refused the turn for a usage limit, which ends at
    /// `until`, in ms since the epoch, if it said.
    pub fn refused(&self, until: Option<i64>) {
        self.began.refused(until);
    }

    /// The turn went through, so its account had room as it began.
    pub fn went(&self) {
        self.began.room();
    }
}

/// Whom entry `id`'s folder names, read with no network and no Keychain: a
/// sign-in in a terminal tells Banda nothing.
pub(super) fn whose(harnesses: &Harnesses, id: &str) -> Option<Whose> {
    sign_ins::whose(&harnesses.find(id)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    /// Whether `one` is out, their folders naming no account.
    fn out(harnesses: &Harnesses, one: &[&str]) -> Option<Option<i64>> {
        harnesses.refusals().out(one, |_| None)
    }

    /// The list Banda knows, each entry with no folder that names anyone.
    fn harnesses() -> Harnesses {
        Harnesses::default()
    }

    #[tokio::test(start_paused = true)]
    async fn a_refusal_with_no_time_holds_a_quarter_of_an_hour() {
        let harnesses = harnesses();
        assert_eq!(out(&harnesses, &["work"]), None);
        harnesses.at_work("work").refused(None);
        assert_eq!(out(&harnesses, &["work"]), Some(None));
        assert_eq!(out(&harnesses, &["home"]), None);
        // An entry of the same subscription is out with it.
        assert_eq!(out(&harnesses, &["home", "work"]), Some(None));
        tokio::time::advance(UNTIMED - MINUTE).await;
        assert_eq!(out(&harnesses, &["work"]), Some(None));
        tokio::time::advance(MINUTE).await;
        assert_eq!(out(&harnesses, &["work"]), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_refusal_holds_till_the_time_its_harness_said() {
        let harnesses = harnesses();
        let until = banda_kernel::now_ms() + 300;
        harnesses.at_work("work").refused(Some(until));
        // One after it that says no time takes none from it.
        harnesses.at_work("work").refused(None);
        tokio::time::advance(UNTIMED * 2).await;
        assert_eq!(out(&harnesses, &["work"]), Some(Some(until)));
        std::thread::sleep(Duration::from_millis(350));
        assert_eq!(out(&harnesses, &["work"]), None);

        // A time that passed already is none said.
        harnesses.at_work("work").refused(Some(until));
        assert_eq!(out(&harnesses, &["work"]), Some(None));
    }

    #[tokio::test(start_paused = true)]
    async fn only_what_began_after_a_refusal_shows_room() {
        let harnesses = harnesses();
        let (earlier, read) = (harnesses.at_work("work"), Began::now(&harnesses, "work"));
        tokio::time::advance(MINUTE).await;
        harnesses.at_work("work").refused(None);
        // A turn and a read that began before it, and end after.
        earlier.went();
        read.room();
        assert_eq!(out(&harnesses, &["work"]), Some(None));

        tokio::time::advance(MINUTE).await;
        harnesses.at_work("work").went();
        assert_eq!(out(&harnesses, &["work"]), None);
        // The next refusal holds again, and room of its subscription's
        // other entry ends it.
        tokio::time::advance(MINUTE).await;
        harnesses.at_work("work").refused(None);
        assert_eq!(out(&harnesses, &["work", "home"]), Some(None));
        tokio::time::advance(MINUTE).await;
        Began::now(&harnesses, "home").room();
        assert_eq!(out(&harnesses, &["work", "home"]), None);
        // For good, whatever that one is signed in to later.
        harnesses.refusals().forget("home");
        assert_eq!(out(&harnesses, &["work", "home"]), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_turn_of_the_sign_in_before_says_nothing_of_the_new_one() {
        let harnesses = harnesses();
        let refusals = harnesses.refusals();
        let late = harnesses.at_work("work");
        harnesses.at_work("work").refused(None);
        refusals.forget("work");
        assert_eq!(out(&harnesses, &["work"]), None);
        late.refused(None);
        assert_eq!(out(&harnesses, &["work"]), None);
        harnesses.at_work("work").refused(None);
        assert_eq!(out(&harnesses, &["work"]), Some(None));

        // Nor does one that went through, or room it had, when the entry is
        // signed in to the subscription refused.
        tokio::time::advance(MINUTE).await;
        let late = harnesses.at_work("home");
        harnesses.at_work("home").went();
        refusals.forget("home");
        late.went();
        assert_eq!(out(&harnesses, &["work", "home"]), Some(None));
    }

    /// A sign-in by hand, in a terminal, tells Banda nothing: its folder
    /// says it.
    #[tokio::test(start_paused = true)]
    async fn another_account_in_the_folder_is_not_the_one_refused() {
        let home = tempfile::tempdir().unwrap();
        let signs_in = |id: &str, organization: &str| {
            let account = serde_json::json!({ "oauthAccount": {
                "accountUuid": id, "organizationUuid": organization } });
            std::fs::write(home.path().join(".claude.json"), account.to_string()).unwrap();
        };
        let mut entry = Harnesses::known().find("claude").unwrap();
        (entry.env).insert(
            "CLAUDE_CONFIG_DIR".into(),
            home.path().display().to_string(),
        );
        let harnesses = Harnesses::new(vec![entry]);
        let out = || {
            let now = |id: &str| whose(&harnesses, id);
            harnesses.refusals().out(&["claude"], now)
        };
        // A folder that names no one yet names no other.
        let unnamed = harnesses.at_work("claude");
        signs_in("acc-1", "org-1");
        unnamed.refused(None);
        assert_eq!(out(), Some(None));
        tokio::time::advance(MINUTE).await;
        harnesses.at_work("claude").went();
        for (id, organization) in [("acc-1", "org-2"), ("acc-2", "org-2")] {
            tokio::time::advance(MINUTE).await;
            let late = harnesses.at_work("claude");
            harnesses.at_work("claude").refused(None);
            assert_eq!(out(), Some(None));
            signs_in(id, organization);
            assert_eq!(out(), None);
            late.refused(None);
            assert_eq!(out(), None);
        }
        harnesses.at_work("claude").refused(None);
        assert_eq!(out(), Some(None));

        // Where the sign-in is a file it says whose it is, though
        // `.claude.json` still names the one before.
        let kept = serde_json::json!({ "claudeAiOauth": { "accountUuid": "acc-9" } });
        let file = home.path().join(".credentials.json");
        std::fs::write(&file, kept.to_string()).unwrap();
        if !cfg!(target_os = "macos") {
            assert_eq!(out(), None);
        }
        std::fs::remove_file(&file).unwrap();
        assert_eq!(out(), Some(None));

        // Nor does the one before lend its time, or its room.
        let until = i64::MAX;
        harnesses.at_work("claude").refused(Some(until));
        assert_eq!(out(), Some(Some(until)));
        signs_in("acc-3", "org-3");
        harnesses.at_work("claude").refused(None);
        assert_eq!(out(), Some(None));
        tokio::time::advance(MINUTE).await;
        harnesses.at_work("claude").refused(Some(until));
        tokio::time::advance(MINUTE).await;
        let refusals = harnesses.refusals();
        let another = Whose::named("acc-4");
        let mut entries = refusals.0.entries.lock().unwrap();
        entries.entry("home".into()).or_default().room = Some((Instant::now(), Some(another)));
        drop(entries);
        let one = refusals.out(&["claude", "home"], |id| whose(&harnesses, id));
        assert_eq!(one, Some(Some(until)));
    }

    #[tokio::test(start_paused = true)]
    async fn it_is_news_when_an_account_is_out_and_when_it_is_not() {
        let harnesses = harnesses();
        let refusals = harnesses.refusals();
        let quiet = async || {
            let waited = tokio::time::timeout(MINUTE, refusals.news()).await;
            waited.is_err()
        };
        harnesses.at_work("work").went();
        assert!(quiet().await, "it had room, and has");
        let read = std::time::Instant::now();
        assert!(!refusals.since("work", Some(read)));
        harnesses.at_work("work").refused(None);
        assert_eq!(refusals.news().await, HashSet::from(["work".to_owned()]));
        assert!(refusals.since("work", None));
        assert!(quiet().await);
        harnesses.at_work("work").went();
        assert_eq!(refusals.news().await, HashSet::from(["work".to_owned()]));
        assert!(quiet().await);

        // Another entry's room may end it, which is said once.
        harnesses.at_work("work").refused(Some(i64::MAX));
        refusals.news().await;
        harnesses.at_work("home").went();
        assert_eq!(refusals.news().await, HashSet::from(["home".to_owned()]));
        harnesses.at_work("home").went();
        assert!(quiet().await);
        refusals.forget("work");
        assert_eq!(refusals.news().await, HashSet::from(["work".to_owned()]));
    }
}
