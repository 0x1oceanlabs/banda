//! A wait on a time (#3300): how `wait` reads one, what it is called,
//! and its moments, on this machine's local clock. [`crate::waits`] keeps
//! it and tells it; this only reads and counts.
//!
//! A time with no zone is this machine's local time. A period of whole
//! days steps on the local calendar, so 09:00 stays 09:00 across a change
//! of summer time; a shorter one steps in milliseconds.

use crate::laters::while_of;
use banda_kernel::Refusal;
use chrono::{DateTime, Days, Local, NaiveDateTime, NaiveTime, TimeDelta, TimeZone};
use std::fmt::Display;

/// A minute, in milliseconds.
pub(crate) const MINUTE: i64 = 60_000;

/// A day, in milliseconds.
pub(crate) const DAY: i64 = 24 * 60 * MINUTE;

/// A wait on a time as asked: what it is, which the same words asked
/// again name too, what it is called where it shows, its first moment,
/// and how long until the next one, if it comes again.
#[derive(Debug, PartialEq)]
pub struct Time {
    pub subject: String,
    pub label: String,
    pub next: i64,
    pub every: Option<i64>,
}

/// When a wait that comes `every` so long, due at `due`, comes next
/// after `now`: the moments missed meanwhile are skipped.
pub fn next(due: i64, every: i64, now: i64) -> i64 {
    next_in(&Local, due, every, now)
}

/// What `wait` is asked at `now`: `at` a moment, or `after` a while, and
/// `every` so long again.
pub fn asked(
    now: i64,
    at: Option<&str>,
    after: Option<&str>,
    every: Option<&str>,
) -> Result<Time, Refusal> {
    asked_in(&Local, now, at, after, every)
}

const WHEN: &str = "%b %-d, %H:%M";

/// A moment, as a line says it: "Dec 14, 09:00".
pub fn when(at: i64) -> String {
    said(&Local, at, WHEN)
}

/// A moment, as an Agent is answered: "2026-12-14 09:00 +01:00".
pub fn whole(at: i64) -> String {
    said(&Local, at, "%Y-%m-%d %H:%M %:z")
}

/// `at` on the clock of `tz`, in the words of `format`.
fn said<Tz: TimeZone>(tz: &Tz, at: i64, format: &str) -> String
where
    Tz::Offset: Display,
{
    let at = tz.timestamp_millis_opt(at).earliest();
    at.map(|at| at.format(format).to_string())
        .unwrap_or_default()
}

fn asked_in<Tz: TimeZone>(
    tz: &Tz,
    now: i64,
    at: Option<&str>,
    after: Option<&str>,
    every: Option<&str>,
) -> Result<Time, Refusal>
where
    Tz::Offset: Display,
{
    let period = |text| match while_of("every", text)? {
        0 => Err(Refusal::invalid(
            "`every` is a while, a millisecond at least.",
        )),
        every => Ok(every),
    };
    let period = every.map(period).transpose()?;
    let first = match (at, after) {
        (Some(at), None) => Some(moment(tz, now, at)?),
        (None, Some(after)) => Some(now.saturating_add(while_of("after", after)?)),
        (None, None) => None,
        (Some(_), Some(_)) => return Err(Refusal::invalid("Give `at` or `after`, not both.")),
    };
    // The same words asked again name the same wait, from its new moment.
    let words = [("at", at), ("after", after), ("every", every)];
    let words = words.into_iter().filter_map(|(field, text)| {
        let text: &str = text?;
        Some(format!("{field} {}", text.trim()))
    });
    let subject = words.collect::<Vec<_>>().join(" ");
    match (first, period) {
        (None, None) => Err(Refusal::invalid("Give `at`, `after` or `every`.")),
        (Some(first), None) if first <= now => {
            Err(Refusal::invalid("That time has passed: give one to come."))
        }
        (Some(first), _) if first - now > banda_look::later::LONGEST => {
            Err(Refusal::invalid("A time is up to a year away."))
        }
        (Some(first), None) => Ok(Time {
            subject,
            label: said(tz, first, WHEN),
            next: first,
            every: None,
        }),
        (first, Some(every)) => {
            let next = next_in(tz, first.unwrap_or(now.saturating_add(every)), every, now);
            let label = match (every % DAY, first) {
                (0, _) => format!("{} {}", said(tz, next, "%H:%M"), days(every / DAY)),
                (_, Some(first)) => {
                    let from = said(tz, first, "%H:%M");
                    format!("every {} from {from}", span(every))
                }
                (_, None) => format!("every {}", span(every)),
            };
            Ok(Time {
                subject,
                label,
                next,
                every: Some(every),
            })
        }
    }
}

/// The moment `text` names, read at `now`: `09:00`, the next such time;
/// `2026-12-14 09:00`, local; or with its zone, as RFC 3339 says it.
fn moment<Tz: TimeZone>(tz: &Tz, now: i64, text: &str) -> Result<i64, Refusal> {
    let text = text.trim();
    if let Ok(at) = DateTime::parse_from_rfc3339(text) {
        return Ok(at.timestamp_millis());
    }
    let dated = [
        "%Y-%m-%d %H:%M",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S",
    ];
    let found = match dated
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(text, f).ok())
    {
        Some(at) => local(tz, at),
        None => NaiveTime::parse_from_str(text, "%H:%M")
            .ok()
            .and_then(|time| {
                let today = tz.timestamp_millis_opt(now).earliest()?.date_naive();
                let at = local(tz, today.and_time(time))?;
                match at > now {
                    true => Some(at),
                    false => local(tz, today.checked_add_days(Days::new(1))?.and_time(time)),
                }
            }),
    };
    found.ok_or_else(|| {
        Refusal::invalid(format!(
            "`at` is a moment, as 09:00, 2026-12-14 09:00 or 2026-12-14T09:00:00+01:00, \
             not \"{text}\"."
        ))
    })
}

/// A local time on the clock of `tz`, in milliseconds: one a change of
/// summer time skips is the moment an hour on.
pub(crate) fn local<Tz: TimeZone>(tz: &Tz, at: NaiveDateTime) -> Option<i64> {
    let found = tz.from_local_datetime(&at).earliest();
    let found = found.or_else(|| {
        tz.from_local_datetime(&(at + TimeDelta::hours(1)))
            .earliest()
    });
    found.map(|at| at.timestamp_millis())
}

fn next_in<Tz: TimeZone>(tz: &Tz, due: i64, every: i64, now: i64) -> i64 {
    let every = every.max(1);
    if due > now {
        return due;
    }
    let missed = (now - due) / every + 1;
    let plain = due.saturating_add(missed.saturating_mul(every));
    if every % DAY != 0 {
        return plain;
    }
    // On the calendar, from the local time it was due at: a day of 23 or
    // 25 hours may leave the count a step off, so it starts one short.
    let Some(start) = tz.timestamp_millis_opt(due).earliest() else {
        return plain;
    };
    let start = start.naive_local();
    let step = |k: i64| {
        let days = u64::try_from(k * (every / DAY)).ok()?;
        local(tz, start.checked_add_days(Days::new(days))?)
    };
    let mut k = (missed - 1).max(1);
    while let Some(at) = step(k) {
        if at > now {
            return at;
        }
        k += 1;
    }
    plain
}

/// "every day", "every 3 days".
fn days(n: i64) -> String {
    match n {
        1 => "every day".into(),
        n => format!("every {n} days"),
    }
}

/// A while shorter than a day, or not a whole number of them, whole:
/// "2 h", "1 h 30 min", "45 s", "1 min 600 ms".
fn span(ms: i64) -> String {
    let (h, min, s) = (ms / (60 * MINUTE), ms / MINUTE % 60, ms / 1000 % 60);
    let parts = [(h, "h"), (min, "min"), (s, "s"), (ms % 1000, "ms")];
    let said: Vec<String> = (parts.iter())
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| format!("{n} {unit}"))
        .collect();
    said.join(" ")
}

/// How long something has lasted, in its two largest units: "12 min",
/// "1 h 30 min", "2 d 3 h". None under a minute.
pub fn lasted(ms: i64) -> Option<String> {
    let unit = if ms < DAY { MINUTE } else { 60 * MINUTE };
    let ms = ms.max(0) / unit * unit;
    let days = (ms >= DAY).then(|| format!("{} d", ms / DAY));
    let rest = Some(span(ms % DAY)).filter(|rest| !rest.is_empty());
    let said: Vec<String> = [days, rest].into_iter().flatten().collect();
    (!said.is_empty()).then(|| said.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, Utc};

    /// 2026-12-13 10:00 UTC.
    const NOW: i64 = 1_797_156_000_000;

    fn at(text: &str) -> i64 {
        DateTime::parse_from_rfc3339(text)
            .unwrap()
            .timestamp_millis()
    }

    #[test]
    fn what_lasted_is_said_in_two_units() {
        let said = |minutes: i64| lasted(minutes * MINUTE + 5_000).unwrap_or_default();
        assert_eq!([said(0), said(12)], ["", "12 min"]);
        assert_eq!([said(90), said(240)], ["1 h 30 min", "4 h"]);
        assert_eq!([said(24 * 60), said(51 * 60)], ["1 d", "2 d 3 h"]);
    }

    #[test]
    fn a_time_of_day_is_the_next_one_to_come_on_the_local_clock() {
        let berlin = FixedOffset::east_opt(3600).unwrap();
        let asked = asked_in(&berlin, NOW, Some("12:00"), None, None).unwrap();
        assert_eq!(asked.next, at("2026-12-13T12:00:00+01:00"));
        assert_eq!(asked.label, "Dec 13, 12:00");
        let passed = asked_in(&berlin, NOW, Some("9:00"), None, None).unwrap();
        assert_eq!(passed.next, at("2026-12-14T09:00:00+01:00"));
    }

    #[test]
    fn a_date_with_no_zone_is_local_and_one_with_a_zone_is_its_own() {
        let berlin = FixedOffset::east_opt(3600).unwrap();
        let local = asked_in(&berlin, NOW, Some("2026-12-14 09:00"), None, None);
        assert_eq!(local.unwrap().next, at("2026-12-14T09:00:00+01:00"));
        let zoned = asked_in(&berlin, NOW, Some("2026-12-14T09:00:00Z"), None, None);
        assert_eq!(zoned.unwrap().next, at("2026-12-14T09:00:00Z"));
    }

    #[test]
    fn a_moment_that_passed_a_wrong_word_and_two_firsts_are_refused() {
        let refused = |at, after, every| asked_in(&Utc, NOW, at, after, every).is_err();
        assert!(refused(Some("2026-12-12 09:00"), None, None));
        assert!(refused(Some("soon"), None, None));
        assert!(refused(None, Some("forever"), None));
        assert!(refused(Some("09:00"), Some("2h"), None));
        assert!(refused(None, None, None));
    }

    #[test]
    fn after_a_while_is_now_and_that_while() {
        let asked = asked_in(&Utc, NOW, None, Some("2h"), None).unwrap();
        assert_eq!(asked.next, NOW + 2 * 60 * MINUTE);
        assert_eq!(asked.every, None);
    }

    #[test]
    fn every_says_its_period_plainly_with_no_floor_and_no_cap() {
        let label = |at, every| asked_in(&Utc, NOW, at, None, Some(every)).unwrap().label;
        assert_eq!(label(Some("09:00"), "1d"), "09:00 every day");
        assert_eq!(label(Some("09:00"), "2d"), "09:00 every 2 days");
        assert_eq!(label(None, "2h"), "every 2 h");
        assert_eq!(label(Some("09:00"), "90m"), "every 1 h 30 min from 09:00");
        assert_eq!(label(None, "0.5m"), "every 30 s");
        assert_eq!(label(None, "1.01m"), "every 1 min 600 ms");
        // Less than a millisecond is no period.
        assert!(asked_in(&Utc, NOW, None, None, Some("0.000001m")).is_err());
        let first = asked_in(&Utc, NOW, None, None, Some("2h")).unwrap();
        assert_eq!(first.next, NOW + 2 * 60 * MINUTE);
    }

    #[test]
    fn the_moments_missed_are_skipped_and_the_next_comes_after_now() {
        let due = at("2026-12-11T09:00:00Z");
        let later = at("2026-12-13T11:00:00Z");
        assert_eq!(next_in(&Utc, due, DAY, later), at("2026-12-14T09:00:00Z"));
        let hourly = next_in(&Utc, due, 60 * MINUTE, later);
        assert_eq!(hourly, at("2026-12-13T12:00:00Z"));
        assert_eq!(next_in(&Utc, later, DAY, due), later);
    }

    #[test]
    fn the_same_words_name_one_wait_and_a_time_is_up_to_a_year_away() {
        let once = |at| asked_in(&Utc, NOW, Some(at), None, None);
        assert_eq!(
            once("09:00").unwrap().subject,
            once(" 09:00").unwrap().subject
        );
        let (this, next) = (once("2026-12-20 12:00"), once("2027-06-20 12:00"));
        assert_ne!(this.unwrap().subject, next.unwrap().subject);
        assert!(once("2028-12-20 12:00").is_err());
        let after = asked_in(&Utc, NOW, None, Some("1h"), None).unwrap();
        assert_eq!(after.subject, "after 1h");
        // By its words, not by its first moment, which moves as it is
        // asked again.
        let daily = asked_in(&Utc, NOW, None, None, Some("1d")).unwrap();
        assert_eq!(daily.subject, "every 1d");
        let from = |at| {
            asked_in(&Utc, NOW, Some(at), None, Some("1d"))
                .unwrap()
                .subject
        };
        assert_ne!(from("09:00"), from("2027-01-05 09:00"));
        assert!(asked_in(&Utc, NOW, Some("2028-12-20 12:00"), None, Some("1d")).is_err());
    }
}
