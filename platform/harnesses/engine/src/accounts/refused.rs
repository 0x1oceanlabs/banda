//! What the turns on an Account say of its limits (#5566): a turn its
//! Harness refused for a usage limit says that the Account is out, also
//! while its limits are not known. Where a new Task starts goes by it
//! ([`super::starts`]) till something that began after the refusal shows
//! room, its time comes, or its sign-in is another. What ends it must show
//! what it was refused for ([`Shows`]): a read of the windows ends no hold
//! (#5570). In memory alone: after a restart one more refused turn says it
//! again.

use super::sign_ins::{self, Whose};
use crate::Harnesses;
use crate::hosts::Held;
use crate::model::AccountStop;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::Instant;

/// How long a refusal that says no time holds, as Codex's: an Account whose
/// limits are never read comes back by it alone.
const UNTIMED: Duration = Duration::from_secs(15 * 60);

/// What a turn was refused for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// Of many requests at once: it says nothing of what the account has
    /// left, unless its Harness says when it ends.
    Brief,
    /// A spent window, which a read of the limits shows.
    Window,
    /// The account itself: no window shows it, so only a turn that goes
    /// through does.
    Account(AccountStop),
}

impl Limit {
    /// Why the account itself is stopped, where that is what it was.
    pub fn account(self) -> Option<AccountStop> {
        match self {
            Limit::Account(why) => Some(why),
            Limit::Brief | Limit::Window => None,
        }
    }
}

/// What showed that an entry had room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shows {
    /// A read of its limits: its windows alone.
    Windows,
    /// A turn that went through: all of it.
    All,
}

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
    /// The latest refusal for each limit: one for another ends none, and
    /// takes no time from it.
    refused: Vec<Refused>,
    /// The latest of each that showed room.
    rooms: Vec<Room>,
}

/// That an entry had room.
#[derive(Clone, Debug)]
struct Room {
    by: Shows,
    /// When it began.
    at: Instant,
    /// Whose sign-in had it.
    whose: Option<Whose>,
}

#[derive(Clone, Debug)]
struct Refused {
    limit: Limit,
    at: Instant,
    /// When it may be used again, in ms since the epoch, if its Harness
    /// said.
    until: Option<i64>,
    /// Whose sign-in it was, by its folder.
    whose: Option<Whose>,
}

/// How long the entries of one subscription are out, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Unusable {
    /// Till when, in ms since the epoch, if that is known.
    pub until: Option<i64>,
    /// The latest stop of the account itself among them.
    pub account: Option<AccountStop>,
}

impl Refused {
    /// How long it still holds.
    fn left(&self) -> Duration {
        match self.until {
            Some(until) => {
                let left = until.saturating_sub(banda_kernel::now_ms());
                Duration::from_millis(left.try_into().unwrap_or(0))
            }
            None => UNTIMED.saturating_sub(self.at.elapsed()),
        }
    }

    fn holds(&self) -> bool {
        !self.left().is_zero()
    }

    /// Whether `room` that an entry of its subscription showed ends it.
    fn ended_by(&self, room: &Room) -> bool {
        (room.by == Shows::All || self.limit.account().is_none())
            && self.at <= room.at
            && Whose::same(&self.whose, &room.whose)
    }
}

impl Refusals {
    /// Entry `id` was signed in or out through Banda, or has another key:
    /// what was said of it before says nothing now.
    pub(super) fn forget(&self, id: &str) {
        let mut entries = self.0.entries.lock().unwrap();
        let entry = entries.entry(id.to_owned()).or_default();
        entry.signed += 1;
        entry.rooms.clear();
        let ends = !std::mem::take(&mut entry.refused).is_empty();
        drop(entries);
        if ends {
            self.tell(id);
        }
    }

    /// Whether entry `id` was refused after `since`: its limits are to be
    /// read anew.
    pub(crate) fn since(&self, id: &str, since: Option<std::time::Instant>) -> bool {
        let entries = self.0.entries.lock().unwrap();
        let mut refused = entries.get(id).into_iter().flat_map(|entry| &entry.refused);
        refused.any(|one| one.holds() && since.is_none_or(|at| one.at.into_std() > at))
    }

    /// Whether the entries of `one`, those of one subscription, are out by
    /// what their turns said; `whose` says whom an entry's folder names now.
    pub(super) fn out(
        &self,
        one: &[&str],
        whose: impl Fn(&str) -> Option<Whose>,
    ) -> Option<Unusable> {
        let mut refused: Vec<_> = {
            let mut entries = self.0.entries.lock().unwrap();
            let rooms = one.iter().filter_map(|id| entries.get(*id));
            let rooms: Vec<_> = rooms.flat_map(|entry| entry.rooms.clone()).collect();
            let mut refused = Vec::new();
            for id in one {
                let Some(entry) = entries.get_mut(*id) else {
                    continue;
                };
                // Room of any of them ends it for good, also where that one
                // is signed in to another subscription later.
                (entry.refused)
                    .retain(|one| one.holds() && !rooms.iter().any(|room| one.ended_by(room)));
                refused.extend(entry.refused.iter().map(|refused| (*id, refused.clone())));
            }
            refused
        };
        // Its folder is read with no lock held.
        refused.retain(|(id, refused)| Whose::same(&refused.whose, &whose(id)));
        let refused = || refused.iter().map(|(_, refused)| refused);
        let last = refused().max_by_key(|one| one.left())?;
        let stops = refused().filter(|one| one.limit.account().is_some());
        Some(Unusable {
            until: last.until,
            account: (stops.max_by_key(|one| one.at)).and_then(|one| one.limit.account()),
        })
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

    /// It was refused for `limit`, till `until` if that is said.
    fn refused(&self, limit: Limit, until: Option<i64>) {
        // One that passed already is of another clock than this one's.
        let until = until.filter(|at| *at > banda_kernel::now_ms());
        let limit = match (limit, until) {
            (Limit::Brief, None) => return,
            // One with an end to come is waited for as a window is.
            (Limit::Brief, Some(_)) => Limit::Window,
            (limit, _) => limit,
        };
        self.say(|entries, whose| {
            let entry = entries.entry(self.id.clone()).or_default();
            let before = (entry.refused.extract_if(.., |one| one.limit == limit))
                .find(|one| one.holds() && Whose::same(&one.whose, &whose));
            entry.refused.push(Refused {
                limit,
                at: Instant::now(),
                until: until.or(before.and_then(|one| one.until)),
                whose,
            });
            true
        });
    }

    /// It showed that the entry had room as it began.
    pub(crate) fn room(&self, by: Shows) {
        self.say(|entries, whose| {
            let entry = entries.entry(self.id.clone()).or_default();
            let room = Room {
                by,
                at: self.at,
                whose,
            };
            let own = entry.refused.extract_if(.., |one| one.ended_by(&room));
            let own = own.filter(Refused::holds).count() > 0;
            let before = entry.rooms.clone();
            if !before.iter().any(|one| one.by == by && one.at >= room.at) {
                entry.rooms.retain(|one| one.by != by);
                entry.rooms.push(room.clone());
            }
            // It may be of the subscription of another entry too, whose
            // refusal it then ends: said once for each.
            let ends = |one: &Refused| {
                one.holds()
                    && one.ended_by(&room)
                    && !before.iter().any(|before| one.ended_by(before))
            };
            own || (entries.values().flat_map(|entry| &entry.refused)).any(ends)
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

    /// Its Harness refused the turn for `limit`, which ends at `until`, in
    /// ms since the epoch, if it said.
    pub fn refused(&self, limit: Limit, until: Option<i64>) {
        self.began.refused(limit, until);
    }

    /// The turn went through, so its account had room as it began.
    pub fn went(&self) {
        self.began.room(Shows::All);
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
    const HOLD: Limit = Limit::Account(AccountStop::OnHold);

    /// Whether `one` is out, their folders naming no account.
    fn out(harnesses: &Harnesses, one: &[&str]) -> Option<Option<i64>> {
        harnesses.refusals().out(one, |_| None).map(|out| out.until)
    }

    /// The list Banda knows, each entry with no folder that names anyone.
    fn harnesses() -> Harnesses {
        Harnesses::default()
    }

    #[tokio::test(start_paused = true)]
    async fn a_refusal_with_no_time_holds_a_quarter_of_an_hour() {
        let harnesses = harnesses();
        assert_eq!(out(&harnesses, &["work"]), None);
        harnesses.at_work("work").refused(Limit::Window, None);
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
        harnesses
            .at_work("work")
            .refused(Limit::Window, Some(until));
        // One after it that says no time takes none from it.
        harnesses.at_work("work").refused(Limit::Window, None);
        tokio::time::advance(UNTIMED * 2).await;
        assert_eq!(out(&harnesses, &["work"]), Some(Some(until)));
        std::thread::sleep(Duration::from_millis(350));
        assert_eq!(out(&harnesses, &["work"]), None);

        // A time that passed already is none said.
        harnesses
            .at_work("work")
            .refused(Limit::Window, Some(until));
        assert_eq!(out(&harnesses, &["work"]), Some(None));
    }

    #[tokio::test(start_paused = true)]
    async fn only_what_began_after_a_refusal_shows_room() {
        let harnesses = harnesses();
        let (earlier, read) = (harnesses.at_work("work"), Began::now(&harnesses, "work"));
        tokio::time::advance(MINUTE).await;
        harnesses.at_work("work").refused(Limit::Window, None);
        // A turn and a read that began before it, and end after.
        earlier.went();
        read.room(Shows::Windows);
        assert_eq!(out(&harnesses, &["work"]), Some(None));

        tokio::time::advance(MINUTE).await;
        harnesses.at_work("work").went();
        assert_eq!(out(&harnesses, &["work"]), None);
        // The next refusal holds again, and room of its subscription's
        // other entry ends it.
        tokio::time::advance(MINUTE).await;
        harnesses.at_work("work").refused(Limit::Window, None);
        assert_eq!(out(&harnesses, &["work", "home"]), Some(None));
        tokio::time::advance(MINUTE).await;
        Began::now(&harnesses, "home").room(Shows::Windows);
        assert_eq!(out(&harnesses, &["work", "home"]), None);
        // For good, whatever that one is signed in to later.
        harnesses.refusals().forget("home");
        assert_eq!(out(&harnesses, &["work", "home"]), None);
    }

    /// An account on hold has room in every window (#5570).
    #[tokio::test(start_paused = true)]
    async fn a_read_ends_no_hold_and_a_turn_that_went_through_ends_all() {
        let harnesses = harnesses();
        let read = async |id: &str| {
            tokio::time::advance(MINUTE).await;
            Began::now(&harnesses, id).room(Shows::Windows);
        };
        harnesses.at_work("work").refused(HOLD, None);
        read("work").await;
        assert_eq!(out(&harnesses, &["work"]), Some(None));
        // Nor does a read of its subscription's other entry.
        read("home").await;
        assert_eq!(out(&harnesses, &["work", "home"]), Some(None));

        // A window refused while it is on hold takes nothing from the hold,
        // and lends it no time: the read ends the window alone.
        let until = banda_kernel::now_ms() + 3_600_000;
        harnesses
            .at_work("work")
            .refused(Limit::Window, Some(until));
        assert_eq!(out(&harnesses, &["work"]), Some(Some(until)));
        read("work").await;
        assert_eq!(out(&harnesses, &["work"]), Some(None));
        // The one that ends last says till when.
        let soon = banda_kernel::now_ms() + 60_000;
        harnesses.at_work("work").refused(Limit::Window, Some(soon));
        assert_eq!(out(&harnesses, &["work"]), Some(None));

        // Of another entry of its subscription, too.
        tokio::time::advance(MINUTE).await;
        harnesses.at_work("home").went();
        assert_eq!(out(&harnesses, &["work", "home"]), None);

        // It ends by its time, whatever was read or refused since.
        harnesses.at_work("work").refused(HOLD, None);
        tokio::time::advance(UNTIMED - MINUTE * 2).await;
        harnesses.at_work("work").refused(Limit::Window, None);
        read("work").await;
        assert_eq!(out(&harnesses, &["work"]), Some(None));
        tokio::time::advance(MINUTE).await;
        assert_eq!(out(&harnesses, &["work"]), None);

        harnesses.at_work("work").refused(HOLD, None);
        harnesses.refusals().forget("work");
        assert_eq!(out(&harnesses, &["work"]), None);
    }

    /// What the account itself is stopped for is said beside a window, and
    /// no longer than it holds; the latest, where there are two.
    #[tokio::test(start_paused = true)]
    async fn why_an_account_is_stopped_is_said_while_that_holds() {
        let harnesses = harnesses();
        let account = |one: &[&str]| harnesses.refusals().out(one, |_| None)?.account;
        let until = i64::MAX;
        harnesses.at_work("work").refused(HOLD, None);
        assert_eq!(account(&["work"]), Some(AccountStop::OnHold));
        tokio::time::advance(MINUTE).await;
        (harnesses.at_work("work")).refused(Limit::Account(AccountStop::Billing), None);
        (harnesses.at_work("home")).refused(Limit::Window, Some(until));
        assert_eq!(account(&["work", "home"]), Some(AccountStop::Billing));
        assert_eq!(account(&["home"]), None);
        assert_eq!(out(&harnesses, &["work", "home"]), Some(Some(until)));
        tokio::time::advance(UNTIMED).await;
        assert_eq!(account(&["work", "home"]), None);
        assert_eq!(out(&harnesses, &["work", "home"]), Some(Some(until)));
    }

    #[tokio::test(start_paused = true)]
    async fn many_requests_at_once_put_nothing_out_unless_an_end_is_said() {
        let harnesses = harnesses();
        harnesses.at_work("work").refused(Limit::Brief, None);
        harnesses.at_work("work").refused(Limit::Brief, Some(1));
        assert_eq!(out(&harnesses, &["work"]), None);
        let until = i64::MAX;
        harnesses.at_work("work").refused(Limit::Brief, Some(until));
        assert_eq!(out(&harnesses, &["work"]), Some(Some(until)));
        tokio::time::advance(MINUTE).await;
        Began::now(&harnesses, "work").room(Shows::Windows);
        assert_eq!(out(&harnesses, &["work"]), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_turn_of_the_sign_in_before_says_nothing_of_the_new_one() {
        let harnesses = harnesses();
        let refusals = harnesses.refusals();
        let late = harnesses.at_work("work");
        harnesses.at_work("work").refused(Limit::Window, None);
        refusals.forget("work");
        assert_eq!(out(&harnesses, &["work"]), None);
        late.refused(Limit::Window, None);
        assert_eq!(out(&harnesses, &["work"]), None);
        harnesses.at_work("work").refused(Limit::Window, None);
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
            (harnesses.refusals().out(&["claude"], now)).map(|out| out.until)
        };
        // A folder that names no one yet names no other.
        let unnamed = harnesses.at_work("claude");
        signs_in("acc-1", "org-1");
        unnamed.refused(Limit::Window, None);
        assert_eq!(out(), Some(None));
        tokio::time::advance(MINUTE).await;
        harnesses.at_work("claude").went();
        for (id, organization) in [("acc-1", "org-2"), ("acc-2", "org-2")] {
            tokio::time::advance(MINUTE).await;
            let late = harnesses.at_work("claude");
            harnesses.at_work("claude").refused(Limit::Window, None);
            assert_eq!(out(), Some(None));
            signs_in(id, organization);
            assert_eq!(out(), None);
            late.refused(Limit::Window, None);
            assert_eq!(out(), None);
        }
        harnesses.at_work("claude").refused(Limit::Window, None);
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
        harnesses
            .at_work("claude")
            .refused(Limit::Window, Some(until));
        assert_eq!(out(), Some(Some(until)));
        signs_in("acc-3", "org-3");
        harnesses.at_work("claude").refused(Limit::Window, None);
        assert_eq!(out(), Some(None));
        tokio::time::advance(MINUTE).await;
        harnesses
            .at_work("claude")
            .refused(Limit::Window, Some(until));
        tokio::time::advance(MINUTE).await;
        let refusals = harnesses.refusals();
        let another = Whose::named("acc-4");
        let mut entries = refusals.0.entries.lock().unwrap();
        entries.entry("home".into()).or_default().rooms = vec![Room {
            by: Shows::All,
            at: Instant::now(),
            whose: Some(another),
        }];
        drop(entries);
        let one = refusals.out(&["claude", "home"], |id| whose(&harnesses, id));
        assert_eq!(one.unwrap().until, Some(until));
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
        harnesses.at_work("work").refused(Limit::Window, None);
        assert_eq!(refusals.news().await, HashSet::from(["work".to_owned()]));
        assert!(refusals.since("work", None));
        assert!(quiet().await);
        harnesses.at_work("work").went();
        assert_eq!(refusals.news().await, HashSet::from(["work".to_owned()]));
        assert!(quiet().await);

        // Another entry's room may end it, which is said once.
        harnesses
            .at_work("work")
            .refused(Limit::Window, Some(i64::MAX));
        refusals.news().await;
        harnesses.at_work("home").went();
        assert_eq!(refusals.news().await, HashSet::from(["home".to_owned()]));
        harnesses.at_work("home").went();
        assert!(quiet().await);
        refusals.forget("work");
        assert_eq!(refusals.news().await, HashSet::from(["work".to_owned()]));
    }
}
