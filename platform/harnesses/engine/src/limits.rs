//! How much of each Harness account's usage limits is spent (ADR 0043,
//! decisions 1 to 4). Claude Code's come from Anthropic with its own
//! sign-in, which the engine reads on its host for that one request
//! ([`claude`]); Codex's from its app-server, which reads its own
//! ([`codex`]). Neither needs a window.
//!
//! The engine reads them every `[limits] every` while a window is open.
//! With none, it reads an entry whose Agents worked since its last read
//! ([`Harnesses::at_work`]), never more often than each 15 minutes, and
//! after a failure waits longer, up to an hour (ADR 0043, decision 4,
//! amended 2026-12-17). Window or not, it reads after an account
//! changed, after a turn was refused for its limit, and when a client or an
//! Agent asks, at most once a minute for each Harness. The last read is
//! kept in the machine's store, with when; one that failed keeps the read
//! before it, and says why. Each kept read says `limits_changed`, whose
//! subject is the Harness's ID; one that finds an account past `[limits]
//! warn` says `limits.warned` too ([`Warned`]), by which an Arc hears of it
//! in time (#3449).

mod antigravity;
pub(crate) mod claude;
mod codex;

pub(crate) use antigravity::login_status as antigravity_login_status;

use crate::accounts::answered::Answered;
use crate::accounts::of_models::rooms;
use crate::accounts::refused::{Began, Shows};
use crate::model::{
    AccountKind, LimitId, LimitWindow, Limits, LimitsFailed, SubscriptionId, WindowKind,
};
use crate::module::Fact;
use crate::{Harness, Harnesses, LimitsSettings, account_changed};
use banda_kernel::{Error, ModuleProject, Participant};
use rusqlite::{Connection, OptionalExtension};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use ts_rs::TS;

/// The name of its listener of the accounts, which reads a Harness again
/// after its account changed: the kernel keeps its place in the log by it.
const LISTENER: &str = "limits";

/// How often the engine looks whether a read is due.
const LOOK: Duration = Duration::from_secs(60);

/// How soon a window's asking reads a Harness again.
const ASKED: Duration = Duration::from_secs(60);

/// How long a Harness that asked Banda to wait is left alone.
const WAIT: Duration = Duration::from_secs(15 * 60);

/// How long a Harness may take to write its sign-in anew: what a read waits
/// before it looks at one once more.
const WRITTEN: Duration = Duration::from_millis(200);

/// How often, at most, a Harness is read with no window open.
const ALONE: Duration = Duration::from_secs(15 * 60);

/// How long, at most, failures put off a read with no window open.
const ALONE_LONGEST: Duration = Duration::from_secs(60 * 60);

/// The module's table: the last read of each Harness, as JSON.
pub(crate) const TABLE: &str = "CREATE TABLE harnesses_limits (
    harness TEXT PRIMARY KEY,
    kept TEXT NOT NULL
)";

use crate::kinds::Kind;

/// What `limits.warned` says of the Harness that is its subject: a window
/// of its account stands at `[limits] warn` or over it. Said once for each
/// entry; who hears it tells the Person once by `id` ([`LimitId`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "harnesses/")]
pub struct Warned {
    pub id: LimitId,
    /// Which of its limits.
    pub limit: WindowKind,
    /// Whether it is for some of the account's models alone.
    pub some_models: bool,
    /// The share spent, from 0 to 100.
    pub used: f64,
    /// When the window starts again, in milliseconds since 1970.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub resets_at: Option<i64>,
}

/// A read as the store keeps it: with which of its windows
/// `limits.warned` said.
#[derive(Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    limits: Limits,
    /// None in a row from before #3449.
    #[serde(default)]
    warned: Vec<LimitId>,
    /// Whose windows those were, as the last read that learned it says: one
    /// that did not is taken to be of the same.
    #[serde(default)]
    whose: Option<String>,
}

/// What a read found.
#[derive(Debug, Default, PartialEq)]
struct Found {
    plan: Option<String>,
    /// The address the account is signed in with.
    email: Option<String>,
    /// The subscription they are of, where the sign-in names it.
    subscription: Option<SubscriptionId>,
    windows: Vec<LimitWindow>,
    note: Option<String>,
    /// It is signed in with what has no limits.
    unlimited: bool,
    /// Its Harness does not say that it may be used, though it says that of
    /// others: what its windows show is then no room.
    shut: bool,
}

impl Found {
    /// What it shows room for: all models by the windows of all, and some
    /// by theirs, each with some left in every one (#5570). Where none is
    /// of all, room in each is room of all.
    fn rooms(&self) -> Vec<Shows> {
        if self.shut {
            return Vec::new();
        }
        let mut left = BTreeMap::new();
        for window in &self.windows {
            *left.entry(window.models()).or_insert(true) &= window.used < 100.0;
        }
        if !left.is_empty() && !left.contains_key(&None) && left.values().all(|left| *left) {
            left.insert(None, true);
        }
        (left.into_iter().filter(|(_, left)| *left))
            .map(|(models, _)| match models {
                Some(models) => Shows::Models(models.to_owned()),
                None => Shows::Windows,
            })
            .collect()
    }

    /// An account with no limits, and why.
    fn none(note: &str) -> Found {
        Found {
            note: Some(note.to_owned()),
            ..Found::default()
        }
    }
}

/// Why a read failed, and how long to leave the Harness alone after.
#[derive(Debug, PartialEq)]
struct Failure {
    why: String,
    wait: Option<Duration>,
    /// The address the account is signed in with, when the read still
    /// said it, as an expired sign-in does.
    email: Option<String>,
    /// The subscription it is signed in to, where it named that: only then
    /// do the limits read before may still be its.
    subscription: Option<SubscriptionId>,
}

impl Failure {
    fn new(why: impl Into<String>) -> Failure {
        Failure {
            why: why.into(),
            wait: None,
            email: None,
            subscription: None,
        }
    }

    /// Another signed in each time the limits were read, so whose those
    /// are is not known.
    fn changed() -> Failure {
        Failure::new("The sign-in changed while its limits were read.")
    }
}

/// When each Harness was last read in this run of the engine.
#[derive(Default)]
struct Tried {
    at: Option<Instant>,
    /// It asked Banda to wait till then.
    until: Option<Instant>,
    reading: bool,
    /// How many reads in a row failed.
    failed: u32,
}

/// Reads the limits and keeps them.
#[derive(Clone)]
pub(crate) struct Reader {
    harnesses: Harnesses,
    /// Where Claude Code's are asked for.
    anthropic: claude::Anthropic,
    /// What a read learns of a sign-in only the Harness says.
    answered: Answered,
    tried: Arc<Mutex<HashMap<String, Tried>>>,
}

impl Reader {
    pub fn new(harnesses: Harnesses, answered: Answered) -> Self {
        Self {
            harnesses,
            anthropic: claude::Anthropic::at(claude::USAGE),
            answered,
            tried: Arc::default(),
        }
    }

    /// Asks for Claude Code's limits at `url`, a stand-in of Anthropic's:
    /// only a test does.
    pub fn anthropic_at(self, url: &str) -> Self {
        Self {
            anthropic: claude::Anthropic::at(url),
            ..self
        }
    }

    /// Reads each Harness as it is due, and again after its account
    /// changed, till the machine's Project closes.
    pub async fn start(&self, project: ModuleProject) -> Result<(), Error> {
        // It holds the Project only as it reads: the listener lets it go.
        let mut changed = project.listen(LISTENER, account_changed()).await?;
        let reader = self.clone();
        let refusals = self.harnesses.refusals();
        tokio::spawn(async move {
            let mut look = tokio::time::interval(LOOK);
            loop {
                tokio::select! {
                    heard = changed.next() => {
                        let Ok(Some(event)) = heard else { break };
                        let (harnesses, settings) = reader.limited();
                        let found = (harnesses.into_iter())
                            .find(|harness| Some(&harness.id) == event.subject.as_ref());
                        if let (Some(harness), Some(project)) = (found, changed.project()) {
                            // A reaction answers at once: the read runs on its own.
                            reader.read(&project, harness, Duration::ZERO, settings.warn, false);
                        }
                        // The read runs on after the ack, so the sign-in that
                        // waits for the reactions is not held: one cut short by
                        // a restart is made again by the next look while a
                        // window is open, or as a window asks.
                        if let Err(error) = changed.ack_through(event.seq).await {
                            tracing::warn!(%error, "the limits' place in the log was not kept");
                        }
                    }
                    news = refusals.news() => {
                        let Some(project) = changed.project() else { break };
                        let alone = !project.window_open(banda_kernel::Can::Act, None);
                        let (harnesses, settings) = reader.limited();
                        for id in news {
                            if let Err(error) = say(&project, &id).await {
                                tracing::warn!(%error, "what a turn said of its limits was not told");
                            }
                            if let Some(harness) = harnesses.iter().find(|one| one.id == id) {
                                let harness = harness.clone();
                                reader.read(&project, harness, settings.every, settings.warn, alone);
                            }
                        }
                    }
                    _ = look.tick() => {
                        let Some(project) = changed.project() else { break };
                        // With no window, only what worked is read, and seldom.
                        let alone = !project.window_open(banda_kernel::Can::Act, None);
                        if alone && !reader.harnesses.ever_worked() {
                            continue;
                        }
                        let (harnesses, settings) = reader.limited();
                        for harness in harnesses {
                            reader.read(&project, harness, settings.every, settings.warn, alone);
                        }
                    }
                }
            }
        });
        Ok(())
    }

    /// Every Harness on whose limits Banda reads, none while `[limits]
    /// read` is off, and `[limits]`: one read of the file. A gateway's
    /// account has none of its Harness's: the gateway bills it.
    fn limited(&self) -> (Vec<Harness>, LimitsSettings) {
        let (harnesses, settings) = self.harnesses.followed();
        let read = |harness: &Harness| {
            harness.enabled
                && harness.kind != AccountKind::Gateway
                && matches!(
                    Kind::of(harness),
                    Some(Kind::Claude | Kind::Codex | Kind::Antigravity)
                )
        };
        let limited = (harnesses.iter())
            .filter(|harness| settings.read && read(harness))
            .cloned()
            .collect();
        (limited, settings)
    }

    /// The last read of every Harness Banda reads, as a window or an
    /// Agent sees it; with `again`, each not read within a minute is read
    /// anew, and says so once kept. With `[limits]` as it read them.
    pub async fn now(
        &self,
        project: &ModuleProject,
        again: bool,
    ) -> Result<(Vec<Limits>, LimitsSettings), Error> {
        let (harnesses, settings) = self.limited();
        if again {
            for harness in &harnesses {
                self.read(project, harness.clone(), ASKED, settings.warn, false);
            }
        }
        let ids: Vec<String> = harnesses.iter().map(|h| h.id.clone()).collect();
        let mut kept = project.read(move |tx| kept_all(tx, &ids)).await?;
        let now = banda_kernel::now_ms();
        for (limits, harness) in kept.iter_mut().zip(&harnesses) {
            if beside_a_plan(harness) {
                *limits = Limits {
                    note: Some("An API key has no limits.".into()),
                    ..unread(&harness.id)
                };
            }
            if harness.kind == AccountKind::Api {
                limits.unlimited = true;
                limits.subscription = None;
            }
            limits.name.clone_from(&harness.name);
            limits.kind = Kind::of(harness).map(|kind| kind.id().to_owned());
            limits.title = (limits.kind.as_deref())
                .and_then(crate::list::program)
                .map(str::to_owned);
            for window in &mut limits.windows {
                if window.resets_at.is_some_and(|at| at <= now) {
                    window.used = 0.0;
                }
            }
        }
        let mut listed = shared(kept);
        for limits in &mut listed {
            limits.models = rooms(&self.harnesses, limits);
        }
        Ok((listed, settings))
    }

    /// Reads `harness` on its own, unless it was within `since`, it is
    /// being read, or it asked Banda to wait; `alone`, with no window
    /// open, also unless its Agents worked since, and within
    /// [`alone_due`]. One a turn was refused on since is read anew within a
    /// minute, whichever it is. A window of it at `warn` or over it is
    /// warned of. One [`beside_a_plan`] is not read.
    fn read(
        &self,
        project: &ModuleProject,
        harness: Harness,
        since: Duration,
        warn: u8,
        alone: bool,
    ) {
        let Some(kind) = Kind::of(&harness).filter(|_| !beside_a_plan(&harness)) else {
            return;
        };
        let refusals = self.harnesses.refusals();
        {
            let mut tried = self.tried.lock().unwrap();
            let tried = tried.entry(harness.id.clone()).or_default();
            let now = Instant::now();
            let refused = refusals.since(&harness.id, tried.at);
            let alone = alone && !refused;
            let since = if refused {
                since.min(ASKED)
            } else if alone {
                alone_due(since, tried.failed)
            } else {
                since
            };
            let recent = tried.at.is_some_and(|at| now - at < since);
            let waits = tried.until.is_some_and(|until| now < until);
            if tried.reading
                || recent
                || waits
                || (alone && !self.harnesses.worked_since(&harness.id, tried.at))
            {
                return;
            }
            (tried.reading, tried.at) = (true, Some(now));
        }
        let (reader, project) = (self.clone(), project.clone());
        let began = Began::now(&self.harnesses, &harness.id);
        tokio::spawn(async move {
            let read = match kind {
                Kind::Claude => claude::read(&harness, &reader.anthropic).await,
                Kind::Codex => codex::read(&*project.environment(), &harness).await,
                Kind::Grok | Kind::OpenCode | Kind::Goose => unreachable!("no limits reader"),
                Kind::Antigravity => {
                    antigravity::read(&*project.environment(), &harness, &reader.answered).await
                }
            };
            let (good, wait) = (
                read.is_ok(),
                read.as_ref().err().and_then(|failure| failure.wait),
            );
            let rooms = read.as_ref().map(Found::rooms).unwrap_or_default();
            match keep(&project, &harness.id, read, warn).await {
                Ok(()) => rooms.into_iter().for_each(|by| began.room(by)),
                Err(error) => {
                    tracing::warn!(%error, harness = harness.id, "the limits read were not kept");
                }
            }
            let mut tried = reader.tried.lock().unwrap();
            let tried = tried.entry(harness.id).or_default();
            tried.reading = false;
            tried.until = wait.map(|wait| Instant::now() + wait);
            tried.failed = if good { 0 } else { tried.failed + 1 };
        });
    }
}

/// Whether `harness` is an API key's account whose folder may be signed in to
/// a plan as well, which it is not billed by: Claude Code keeps the two
/// apart, and its limits are read with the plan's. Codex and Antigravity
/// say themselves what they run on.
fn beside_a_plan(harness: &Harness) -> bool {
    harness.kind == AccountKind::Api && Kind::of(harness) == Some(Kind::Claude)
}

/// Keeps a read of Harness `id`'s limits and says so; and each window of it
/// at `warn` or over it not said yet. One that failed keeps the windows
/// there were only while the sign-in names the subscription they are of
/// (ADR 0221, decision 4).
async fn keep(
    project: &ModuleProject,
    id: &str,
    read: Result<Found, Failure>,
    warn: u8,
) -> Result<(), Error> {
    let id = id.to_owned();
    let owner = said_by(project);
    let here = project.id();
    project
        .write(move |tx| {
            let now = banda_kernel::now_ms();
            let Kept {
                mut limits,
                warned,
                mut whose,
            } = kept(tx.sql(), &id)?.unwrap_or_else(|| Kept {
                limits: unread(&id),
                warned: Vec::new(),
                whose: None,
            });
            let mut near = Vec::new();
            match read {
                Ok(found) => {
                    // Of a subscription not known, they are this entry's, as
                    // its address is signed in.
                    let learned = match (&found.subscription, &found.email) {
                        (Some(subscription), _) => Some(subscription.to_string()),
                        (None, Some(email)) => {
                            Some(format!("{here} {id} {}", email.to_lowercase()))
                        }
                        (None, None) => None,
                    };
                    let account =
                        (learned.or(whose.take())).unwrap_or_else(|| format!("{here} {id}"));
                    near = windows_of(&account, &found.windows);
                    whose = Some(account);
                    limits = Limits {
                        plan: found.plan,
                        email: found.email,
                        subscription: found.subscription,
                        windows: found.windows,
                        note: found.note,
                        unlimited: found.unlimited,
                        shut: found.shut,
                        read_at: Some(now),
                        failed: None,
                        ..limits
                    };
                }
                Err(failure) => {
                    let same = failure.subscription.is_some()
                        && failure.subscription == limits.subscription;
                    if !same {
                        limits = unread(&id);
                    }
                    if let Some(subscription) = failure.subscription {
                        whose = Some(subscription.to_string());
                    }
                    limits.subscription = failure.subscription;
                    limits.email = failure.email;
                    limits.failed = Some(LimitsFailed {
                        at: now,
                        why: failure.why,
                    });
                }
            }
            let (kept, new) = match limits.failed {
                Some(_) => (warned, Vec::new()),
                None => to_warn(near, &warned, warn),
            };
            let text = serde_json::to_string(&Kept {
                limits,
                warned: kept,
                whose,
            })?;
            tx.sql().execute(
                "INSERT INTO harnesses_limits (harness, kept) VALUES (?1, ?2)
                 ON CONFLICT (harness) DO UPDATE SET kept = excluded.kept",
                (&id, &text),
            )?;
            tx.say(&Fact::LimitsChanged, Some(&id), owner)?;
            for warned in new {
                tx.say(&Fact::LimitsWarned(warned), Some(&id), owner)?;
            }
            Ok(())
        })
        .await
}

/// Says that Harness `id`'s limits, or whether it is out by its turns, read
/// otherwise.
async fn say(project: &ModuleProject, id: &str) -> Result<(), Error> {
    let (id, owner) = (id.to_owned(), said_by(project));
    let said = project.write(move |tx| tx.say(&Fact::LimitsChanged, Some(&id), owner).map(|_| ()));
    said.await
}

/// Whom what is known of the machine's limits is said by.
fn said_by(project: &ModuleProject) -> Participant {
    Participant::Person(project.owner())
}

/// How long after its last read a Harness is read again with no window
/// open, every `every` but not under [`ALONE`], when its last `failed`
/// reads in a row failed: once as long after the first, twice after the
/// second, four times after more, but not over [`ALONE_LONGEST`], unless
/// `every` is longer.
fn alone_due(every: Duration, failed: u32) -> Duration {
    let every = every.max(ALONE);
    let times = 1 << failed.saturating_sub(1).min(2);
    (every * times).min(every.max(ALONE_LONGEST))
}

/// `account`'s windows, each as it would be warned of.
fn windows_of(account: &str, windows: &[LimitWindow]) -> Vec<Warned> {
    (windows.iter())
        .map(|window| Warned {
            id: LimitId::of(account, &window.id, window.resets_at),
            limit: window.kind,
            some_models: window.models().is_some(),
            used: window.used,
            resets_at: window.resets_at,
        })
        .collect()
}

/// Of the windows `now`, those to warn of: at `warn` or over it, and not
/// among `said`. With them, what is said from now on of those there are;
/// a window that names no end is forgotten as it falls under `warn`, the
/// one sign that it started anew.
fn to_warn(now: Vec<Warned>, said: &[LimitId], warn: u8) -> (Vec<LimitId>, Vec<Warned>) {
    let past = |window: &Warned| window.used >= f64::from(warn);
    let stays = |window: &&Warned| {
        past(window) || (window.resets_at.is_some() && said.contains(&window.id))
    };
    let kept = now.iter().filter(stays).map(|window| window.id).collect();
    let new = |window: &Warned| past(window) && !said.contains(&window.id);
    (kept, now.into_iter().filter(new).collect())
}

/// The limits of `kept`, in their order: an entry signed in to the
/// subscription of an earlier one shares its limits, so it is not listed,
/// and its ID goes in the earlier one's `also`. That one keeps its place and
/// name, with the reading of the two that worked last. One whose sign-in
/// names no subscription is joined with none (ADR 0221, decisions 2 and 3).
fn shared(kept: Vec<Limits>) -> Vec<Limits> {
    let mut listed: Vec<Limits> = Vec::new();
    for mut limits in kept {
        limits.also.clear();
        let first = (listed.iter_mut())
            .find(|one| one.subscription.is_some() && one.subscription == limits.subscription);
        let Some(first) = first else {
            listed.push(limits);
            continue;
        };
        first.also.push(limits.harness.clone());
        let email = first.email.take().or(limits.email.take());
        if limits.read_at > first.read_at {
            let one = std::mem::take(first);
            *first = Limits {
                harness: one.harness,
                name: one.name,
                also: one.also,
                ..limits
            };
        }
        first.email = email;
    }
    listed
}

/// A Harness not read yet. Its name is the list's, as a window reads it.
fn unread(id: &str) -> Limits {
    Limits {
        harness: id.to_owned(),
        ..Limits::default()
    }
}

/// The kept read of Harness `id`: as [`Kept`], or as [`Limits`] alone.
fn kept<T: DeserializeOwned>(sql: &Connection, id: &str) -> Result<Option<T>, Error> {
    let text: Option<String> = sql
        .query_row(
            "SELECT kept FROM harnesses_limits WHERE harness = ?1",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    // A row from an older Banda that does not read is read again.
    Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
}

/// The kept read of each of `ids`, in their order: unread for one never
/// read.
fn kept_all(sql: &Connection, ids: &[String]) -> Result<Vec<Limits>, Error> {
    (ids.iter())
        .map(|id| Ok(kept(sql, id)?.unwrap_or_else(|| unread(id))))
        .collect()
}

/// A window from a share spent, which a Harness says out of 100.
fn window(
    id: String,
    (kind, label): (WindowKind, String),
    used: f64,
    resets_at: Option<i64>,
    lasts: Option<i64>,
) -> LimitWindow {
    LimitWindow {
        id,
        kind,
        label,
        used: used.clamp(0.0, 100.0),
        resets_at,
        lasts,
    }
}

/// The milliseconds since 1970 of an RFC 3339 time, as Anthropic writes
/// one: `2026-11-04T12:00:00.123456+00:00`.
pub(crate) fn instant(text: &str) -> Option<i64> {
    let (date, time) = text.split_once(['T', 't', ' '])?;
    let mut date = date.splitn(3, '-').map(str::parse::<i64>);
    let (year, month, day) = (date.next()?.ok()?, date.next()?.ok()?, date.next()?.ok()?);
    let zone = time.find(['Z', 'z', '+', '-'])?;
    let (clock, offset) = time.split_at(zone);
    let (clock, fraction) = clock.split_once('.').unwrap_or((clock, ""));
    let mut clock = clock.splitn(3, ':').map(str::parse::<i64>);
    let (hour, minute, second) = (
        clock.next()?.ok()?,
        clock.next()?.ok()?,
        clock.next()?.ok()?,
    );
    let millis = format!("{fraction:0<3}")
        .get(..3)
        .and_then(|ms| ms.parse::<i64>().ok())?;
    let offset = match offset.as_bytes().first()? {
        b'Z' | b'z' => 0,
        sign => {
            let (hours, minutes) = offset[1..].split_once(':')?;
            let minutes = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;
            if *sign == b'-' { -minutes } else { minutes }
        }
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from 1970-01-01 of a date in the Gregorian calendar.
    let (y, m) = if month <= 2 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * m + 2) / 5 + day - 1;
    let of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    let days = era * 146_097 + of_cycle - 719_468;
    let seconds = days * 86_400 + hour * 3600 + minute * 60 + second - offset * 60;
    Some(seconds * 1000 + millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Room of all models, and of some, each by its own windows (#5570).
    #[test]
    fn a_read_shows_room_for_all_models_and_for_some_apart() {
        let of = |label: &str, used: f64| {
            let kind = (WindowKind::Weekly, label.to_owned());
            window(label.to_owned(), kind, used, None, None)
        };
        let rooms = |windows: &[(&str, f64)]| {
            let windows = windows.iter().map(|(label, used)| of(label, *used));
            let windows = windows.collect();
            let found = Found {
                windows,
                ..Found::default()
            };
            found.rooms()
        };
        let fable = || Shows::Models("Fable".into());
        let week = |all, fable| [("Weekly", all), ("Weekly · Fable", fable)];
        assert_eq!(rooms(&week(40.0, 10.0)), [Shows::Windows, fable()]);
        assert_eq!(rooms(&week(40.0, 100.0)), [Shows::Windows]);
        assert_eq!(rooms(&week(100.0, 10.0)), [fable()]);
        // Every window of the same has to have some left.
        let both = [("Session · Fable", 100.0), ("Weekly · Fable", 10.0)];
        assert_eq!(rooms(&both), []);
        // With no window of all, those there are say it.
        let apart = [("Weekly · Fable", 10.0)];
        assert_eq!(rooms(&apart), [Shows::Windows, fable()]);
        assert_eq!(rooms(&[]), []);
    }

    #[test]
    fn times_read_as_anthropic_writes_them() {
        assert_eq!(instant("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            instant("2026-11-04T12:30:15.123456+00:00"),
            Some(1_793_795_415_123)
        );
        assert_eq!(
            instant("2026-11-04T14:30:15+02:00"),
            instant("2026-11-04T12:30:15Z")
        );
        assert_eq!(instant("2024-02-29T00:00:00Z"), Some(1_709_164_800_000));
        assert_eq!(instant("tomorrow"), None);
    }

    fn entry(id: &str, subscription: Option<SubscriptionId>, read_at: Option<i64>) -> Limits {
        Limits {
            harness: id.into(),
            name: id.to_uppercase(),
            subscription,
            read_at,
            note: read_at.map(|at| at.to_string()),
            ..Limits::default()
        }
    }

    #[test]
    fn entries_signed_in_to_one_subscription_share_its_limits() {
        let mine = |kind| Some(SubscriptionId::of(kind, ["acc-1", "org-1"]));
        let team = Some(SubscriptionId::of(Kind::Claude, ["acc-1", "org-2"]));
        let address = |mut limits: Limits| {
            limits.email = Some("p@example.com".into());
            limits
        };
        let listed = shared(vec![
            entry("claude", mine(Kind::Claude), None),
            entry("codex", mine(Kind::Codex), None),
            address(entry("team", team, None)),
            address(entry("again", mine(Kind::Claude), None)),
            address(entry("nobody", None, None)),
            address(entry("nobody-too", None, None)),
        ]);
        let said: Vec<(&str, Vec<&str>)> = (listed.iter())
            .map(|l| {
                (
                    l.harness.as_str(),
                    l.also.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                ("claude", vec!["again"]),
                ("codex", vec![]),
                ("team", vec![]),
                ("nobody", vec![]),
                ("nobody-too", vec![]),
            ]
        );
        assert_eq!(listed[0].email.as_deref(), Some("p@example.com"));
    }

    #[test]
    fn a_subscriptions_reading_is_the_last_that_worked_under_the_first_entrys_name() {
        let mine = Some(SubscriptionId::of(Kind::Claude, ["acc-1", "org-1"]));
        let mut failed = entry("a", mine, None);
        failed.failed = Some(LimitsFailed {
            at: 9,
            why: "Offline".into(),
        });
        for (first, others, last) in [
            (failed.clone(), vec![Some(3)], Some("3")),
            (entry("a", mine, Some(2)), vec![Some(5), Some(4)], Some("5")),
            (entry("a", mine, Some(6)), vec![Some(5), None], Some("6")),
        ] {
            let mut kept = vec![first];
            kept.extend(others.iter().map(|at| entry("b", mine, *at)));
            let listed = shared(kept);
            let [one] = &listed[..] else {
                panic!("{listed:?}")
            };
            assert_eq!((one.harness.as_str(), one.name.as_str()), ("a", "A"));
            assert_eq!(one.also.len(), others.len());
            assert_eq!((one.note.as_deref(), &one.failed), (last, &None));
        }
        let listed = shared(vec![failed, entry("b", mine, None)]);
        assert!(listed[0].failed.is_some(), "none worked");
    }

    #[test]
    fn a_window_past_warn_is_said_once_till_it_starts_anew() {
        const WEEK: i64 = 7 * 24 * 3_600_000;
        let week = |account: &str, used: f64, resets_at| {
            let kind = (WindowKind::Weekly, "Weekly".to_owned());
            windows_of(
                account,
                &[window("week".into(), kind, used, resets_at, None)],
            )
        };
        // What is said of `now` at `warn`, and what is kept as said.
        let mut said = Vec::new();
        let mut tell = |now: Vec<Warned>, warn: u8| {
            let (kept, new) = to_warn(now, &said, warn);
            said = kept;
            new.len()
        };
        let me = "claude p@example.com";
        assert_eq!(tell(week(me, 79.9, Some(WEEK)), 80), 0, "under it");
        assert_eq!(tell(week(me, 80.0, Some(WEEK)), 80), 1);
        assert_eq!(tell(week(me, 99.0, Some(WEEK - 400)), 80), 0, "once");
        assert_eq!(tell(week(me, 79.0, Some(WEEK)), 80), 0, "a step back");
        assert_eq!(tell(week(me, 81.0, Some(WEEK)), 80), 0, "once for a window");
        assert_eq!(
            tell(week(me, 85.0, Some(2 * WEEK)), 90),
            0,
            "the next window"
        );
        assert_eq!(
            tell(week(me, 85.0, Some(2 * WEEK)), 80),
            1,
            "`warn` came down"
        );
        let other = "claude w@example.com";
        assert_eq!(
            tell(week(other, 85.0, Some(2 * WEEK)), 80),
            1,
            "another account"
        );
        assert_eq!(tell(week(me, 85.0, None), 80), 1, "one that names no end");
        assert_eq!(tell(week(me, 1.0, None), 80), 0);
        assert_eq!(tell(week(me, 85.0, None), 80), 1, "started anew");
    }

    #[test]
    fn with_no_window_a_read_waits_longer_after_each_failure_up_to_an_hour() {
        let minutes = |m: u64| Duration::from_secs(m * 60);
        let waits = |every| {
            (0..5)
                .map(|failed| alone_due(every, failed))
                .collect::<Vec<_>>()
        };
        assert_eq!(waits(minutes(15)), [15, 15, 30, 60, 60].map(minutes));
        assert_eq!(
            waits(minutes(5)),
            [15, 15, 30, 60, 60].map(minutes),
            "never under 15"
        );
        assert_eq!(
            waits(minutes(90)),
            [90, 90, 90, 90, 90].map(minutes),
            "a longer every"
        );
    }

    #[test]
    fn an_entry_worked_while_held_and_once_after() {
        let harnesses = Harnesses::default();
        assert!(!harnesses.worked_since("claude", None), "never at work");
        let held = harnesses.at_work("claude");
        let read = Instant::now();
        assert!(harnesses.worked_since("claude", Some(read)), "at work now");
        drop(held);
        assert!(harnesses.worked_since("claude", Some(read)), "worked since");
        assert!(
            !harnesses.worked_since("claude", Some(Instant::now())),
            "not since"
        );
        assert!(!harnesses.worked_since("codex", None));
    }

    #[test]
    fn a_harness_is_read_by_what_it_runs() {
        let mut harness = Harnesses::known().find("claude").unwrap();
        assert_eq!(Kind::of(&harness), Some(Kind::Claude));
        harness.id = "work".into();
        assert_eq!(Kind::of(&harness), Some(Kind::Claude), "a second account");
        harness.cli.as_mut().unwrap().program = "/opt/claude-work".into();
        assert_eq!(Kind::of(&harness), Some(Kind::Claude), "by its variable");
        harness.cli = None;
        assert_eq!(Kind::of(&harness), None);
        let codex = Harnesses::known().find("codex").unwrap();
        assert_eq!(Kind::of(&codex), Some(Kind::Codex));
        let antigravity = Harnesses::known().find("antigravity").unwrap();
        assert_eq!(Kind::of(&antigravity), Some(Kind::Antigravity));
    }
}
