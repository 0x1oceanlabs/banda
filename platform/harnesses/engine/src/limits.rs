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
//! amended 2026-12-17). Entries signed in to one account are read once,
//! the read kept for each. Window or not, it reads after an account
//! changed and when a client or an Agent asks, at most once a minute for
//! each Harness. The last read is
//! kept in the machine's store, with when; one that failed keeps the read
//! before it, and says why. Each kept read says `limits_changed`, whose
//! subject is the Harness's ID; one that finds an account past `[limits]
//! warn` says `limits.warned` too ([`Warned`]), by which an Arc hears of it
//! in time (#3449).

mod antigravity;
pub(crate) mod claude;
mod codex;

pub(crate) use antigravity::login_status as antigravity_login_status;

use crate::model::{LimitId, LimitWindow, Limits, LimitsFailed, WindowKind};
use crate::{Harness, Harnesses, LimitsSettings, account_changed};
use banda_kernel::{Error, ModuleProject, Participant};
use rusqlite::{Connection, OptionalExtension};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use ts_rs::TS;

/// What a kept read says; its subject is the Harness's ID.
pub(crate) const LIMITS_CHANGED: &str = "limits_changed";

/// What a read says that finds an account past `[limits] warn`; its
/// subject is the Harness's ID, its payload a [`Warned`].
const LIMITS_WARNED: &str = "limits.warned";

/// The version of `limits_changed` and of `limits.warned`.
const VERSION: u32 = 1;

/// The name of its listener of the accounts, which reads a Harness again
/// after its account changed: the kernel keeps its place in the log by it.
const LISTENER: &str = "limits";

/// How often the engine looks whether a read is due.
const LOOK: Duration = Duration::from_secs(60);

/// How soon a window's asking reads a Harness again.
const ASKED: Duration = Duration::from_secs(60);

/// How long a Harness that asked Banda to wait is left alone.
const WAIT: Duration = Duration::from_secs(15 * 60);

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
}

/// What a read found.
#[derive(Clone, Debug, Default, PartialEq)]
struct Found {
    plan: Option<String>,
    /// The address the account is signed in with.
    email: Option<String>,
    windows: Vec<LimitWindow>,
    note: Option<String>,
}

impl Found {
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
}

impl Failure {
    fn new(why: impl Into<String>) -> Failure {
        Failure {
            why: why.into(),
            wait: None,
            email: None,
        }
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
    /// Its account, as the last read named it ([`account_of`]).
    account: Option<String>,
}

/// Reads the limits and keeps them.
#[derive(Clone)]
pub(crate) struct Reader {
    harnesses: Harnesses,
    /// Where Claude Code's are asked for.
    anthropic: claude::Anthropic,
    tried: Arc<Mutex<HashMap<String, Tried>>>,
}

impl Reader {
    pub fn new(harnesses: Harnesses) -> Self {
        Self {
            harnesses,
            anthropic: claude::Anthropic::at(claude::USAGE),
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
                    _ = look.tick() => {
                        let Some(project) = changed.project() else { break };
                        // With no window, only what worked is read, and seldom.
                        let alone = !project.window_open(banda_kernel::Can::Act, None);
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
                && harness.kind != crate::model::AccountKind::Gateway
                && Kind::of(harness).is_some()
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
        let kinds = harnesses.iter().map(Kind::of);
        Ok((shared(kept.into_iter().zip(kinds)), settings))
    }

    /// Reads `harness` on its own, unless it was within `since`, it is
    /// being read, it asked Banda to wait, or another entry of its account
    /// was read well within `since`; `alone`, with no window open, also
    /// unless its Agents worked since, and within [`alone_due`]. A good
    /// read is kept for each entry of its account; a window of it at
    /// `warn` or over it is warned of.
    fn read(
        &self,
        project: &ModuleProject,
        harness: Harness,
        since: Duration,
        warn: u8,
        alone: bool,
    ) {
        let Some(kind) = Kind::of(&harness) else {
            return;
        };
        {
            let mut all = self.tried.lock().unwrap();
            let tried = all.entry(harness.id.clone()).or_default();
            let now = Instant::now();
            let since = if alone {
                alone_due(since, tried.failed)
            } else {
                since
            };
            let worked = !alone || self.harnesses.worked_since(&harness.id, tried.at);
            let (at, until, reading) = (tried.at, tried.until, tried.reading);
            let account = tried.account.clone();
            let fresh = |at: Option<Instant>| at.is_some_and(|at| now - at < since);
            // One read at once, as after an account changed, asks no other.
            let shared = !since.is_zero()
                && account.is_some_and(|account| {
                    all.iter().any(|(id, other)| {
                        *id != harness.id
                            && other.account.as_ref() == Some(&account)
                            && (other.reading || (other.failed == 0 && fresh(other.at)))
                    })
                });
            if reading || !worked || shared || fresh(at) || until.is_some_and(|until| now < until) {
                return;
            }
            let tried = all.entry(harness.id.clone()).or_default();
            (tried.reading, tried.at) = (true, Some(now));
        }
        let (reader, project) = (self.clone(), project.clone());
        tokio::spawn(async move {
            let read = match kind {
                Kind::Claude => claude::read(&harness, &reader.anthropic).await,
                Kind::Codex => codex::read(&*project.environment(), &harness).await,
                Kind::Antigravity => antigravity::read(&*project.environment(), &harness).await,
            };
            let account = account_of(kind, &read);
            let good = read.as_ref().ok().cloned();
            let wait = read.as_ref().err().and_then(|failure| failure.wait);
            // A good read is the account's: the other entries signed in to
            // it keep it as theirs. A failure may be one entry's sign-in.
            let others = match (&account, &good) {
                (Some(account), Some(_)) => reader.others_of(&harness.id, account),
                _ => Vec::new(),
            };
            if let Err(error) = keep(&project, (&harness.id, kind), read, warn).await {
                tracing::warn!(%error, harness = harness.id, "the limits read were not kept");
            }
            for id in &others {
                let found = Ok(good.clone().unwrap_or_default());
                if let Err(error) = keep(&project, (id, kind), found, warn).await {
                    tracing::warn!(%error, harness = id, "the limits read were not kept");
                }
            }
            let mut all = reader.tried.lock().unwrap();
            let now = Instant::now();
            for id in &others {
                let other = all.entry(id.clone()).or_default();
                (other.at, other.failed) = (Some(now), 0);
            }
            let tried = all.entry(harness.id).or_default();
            tried.reading = false;
            tried.until = wait.map(|wait| now + wait);
            tried.failed = if good.is_some() { 0 } else { tried.failed + 1 };
            if account.is_some() {
                tried.account = account;
            }
        });
    }

    /// The entries but `id` whose last read named `account`.
    fn others_of(&self, id: &str, account: &str) -> Vec<String> {
        let all = self.tried.lock().unwrap();
        (all.iter())
            .filter(|(other, tried)| *other != id && tried.account.as_deref() == Some(account))
            .map(|(other, _)| other.clone())
            .collect()
    }
}

/// Keeps a read of Harness `id`'s limits, over the one before when it
/// failed, and says so; and each window of it at `warn` or over it not
/// said yet.
async fn keep(
    project: &ModuleProject,
    (id, kind): (&str, Kind),
    read: Result<Found, Failure>,
    warn: u8,
) -> Result<(), Error> {
    let id = id.to_owned();
    let owner = Participant::Person(project.owner());
    let here = project.id();
    project
        .write(move |tx| {
            let now = banda_kernel::now_ms();
            let Kept { mut limits, warned } = kept(tx.sql(), &id)?.unwrap_or_else(|| Kept {
                limits: unread(&id),
                warned: Vec::new(),
            });
            let was = limits.email.take();
            let mut near = Vec::new();
            match read {
                Ok(found) => {
                    // One that did not learn whose the account is found the
                    // one before it; one with no address is this entry's.
                    let account = match found.email.as_ref().or(was.as_ref()) {
                        Some(email) => format!("{} {}", kind.id(), email.to_ascii_lowercase()),
                        None => format!("{here} {id}"),
                    };
                    near = windows_of(&account, &found.windows);
                    limits = Limits {
                        plan: found.plan,
                        email: found.email,
                        windows: found.windows,
                        note: found.note,
                        read_at: Some(now),
                        failed: None,
                        ..limits
                    };
                }
                Err(Failure { why, email, .. }) => {
                    // Another account signed in since: the windows are not its.
                    if let (Some(was), Some(email)) = (&was, &email)
                        && !was.eq_ignore_ascii_case(email)
                    {
                        limits.windows.clear();
                    }
                    limits.failed = Some(LimitsFailed { at: now, why });
                    limits.email = email.or(was);
                }
            }
            let (kept, new) = match limits.failed {
                Some(_) => (warned, Vec::new()),
                None => to_warn(near, &warned, warn),
            };
            let text = serde_json::to_string(&Kept {
                limits,
                warned: kept,
            })?;
            tx.sql().execute(
                "INSERT INTO harnesses_limits (harness, kept) VALUES (?1, ?2)
                 ON CONFLICT (harness) DO UPDATE SET kept = excluded.kept",
                (&id, &text),
            )?;
            tx.emit(
                LIMITS_CHANGED,
                VERSION,
                Some(&id),
                owner,
                &serde_json::Value::Null,
            )?;
            for warned in new {
                tx.emit(LIMITS_WARNED, VERSION, Some(&id), owner, &warned)?;
            }
            Ok(())
        })
        .await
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

/// The account a read names, by its Kind and address: none for one that
/// names no address, which is never taken for another entry's.
fn account_of(kind: Kind, read: &Result<Found, Failure>) -> Option<String> {
    let email = match read {
        Ok(found) => found.email.as_ref(),
        Err(failure) => failure.email.as_ref(),
    };
    email.map(|email| format!("{} {}", kind.id(), email.to_ascii_lowercase()))
}

/// `account`'s windows, each as it would be warned of.
fn windows_of(account: &str, windows: &[LimitWindow]) -> Vec<Warned> {
    (windows.iter())
        .map(|window| Warned {
            id: LimitId::of(account, &window.id, window.resets_at),
            limit: window.kind,
            some_models: window.some_models(),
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

/// The limits of `kept`, in their order, each with its entry's Kind: an
/// entry signed in to the same account as an earlier one of its Kind
/// shares its limits, so it is not listed, and its ID goes in the
/// earlier one's `also` (ADR 0055, decision 1). One with no email is
/// never merged.
fn shared(kept: impl IntoIterator<Item = (Limits, Option<Kind>)>) -> Vec<Limits> {
    let mut listed: Vec<(Limits, Option<Kind>)> = Vec::new();
    for (mut limits, kind) in kept {
        limits.also.clear();
        let first = limits.email.as_deref().and_then(|email| {
            listed.iter_mut().find(|(earlier, of)| {
                *of == kind
                    && (earlier.email.as_deref()).is_some_and(|e| e.eq_ignore_ascii_case(email))
            })
        });
        match first {
            Some((earlier, _)) => earlier.also.push(limits.harness),
            None => listed.push((limits, kind)),
        }
    }
    listed.into_iter().map(|(limits, _)| limits).collect()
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

    #[test]
    fn entries_signed_in_to_one_account_share_its_limits() {
        let entry = |id: &str, email: Option<&str>, kind| {
            let limits = Limits {
                harness: id.into(),
                email: email.map(Into::into),
                ..Limits::default()
            };
            (limits, Some(kind))
        };
        let listed = shared([
            entry("claude", Some("p@example.com"), Kind::Claude),
            entry("codex", Some("p@example.com"), Kind::Codex),
            entry("work", Some("w@example.com"), Kind::Claude),
            entry("again", Some("P@example.com"), Kind::Claude),
            entry("nobody", None, Kind::Claude),
            entry("nobody-too", None, Kind::Claude),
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
                ("work", vec![]),
                ("nobody", vec![]),
                ("nobody-too", vec![]),
            ]
        );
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
    fn an_account_is_its_kind_and_address_and_one_with_none_is_no_others() {
        let found = |email: Option<&str>| Found {
            email: email.map(str::to_owned),
            ..Found::default()
        };
        let read = Ok(found(Some("P@Example.com")));
        assert_eq!(
            account_of(Kind::Claude, &read).as_deref(),
            Some("claude p@example.com")
        );
        assert_eq!(
            account_of(Kind::Codex, &read).as_deref(),
            Some("codex p@example.com")
        );
        assert_eq!(account_of(Kind::Claude, &Ok(found(None))), None);
        let failed = Failure {
            email: Some("p@example.com".into()),
            ..Failure::new("expired")
        };
        assert_eq!(
            account_of(Kind::Claude, &Err(failed)).as_deref(),
            Some("claude p@example.com")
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
