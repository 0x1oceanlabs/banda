//! The word ahead of a sign-in's end (ADR 0158, decision 3): five days
//! before the day it ends, and on it, the Person is told once. The
//! engine works out which sign-ins are due a word and keeps which it
//! gave, so each is given once on the machine, whichever window asks.

use super::AccountSignIn;
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A day, in ms.
const DAY: i64 = 24 * 60 * 60 * 1000;

/// How long before a sign-in ends the first word comes.
const AHEAD: i64 = 5 * DAY;

/// How long a word given is kept: past it, its sign-in is long gone.
const KEPT: i64 = 30 * DAY;

/// The module's table: the words given, one per sign-in's end and word.
pub(crate) const TABLE: &str = "CREATE TABLE harnesses_words_ahead (
    account TEXT NOT NULL,
    ends INTEGER NOT NULL,
    word TEXT NOT NULL,
    PRIMARY KEY (account, ends, word)
)";

/// Which word a sign-in is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "harnesses/")]
pub enum Word {
    /// It ends within five days.
    Ahead,
    /// It ends within a day, or has ended.
    Today,
}

/// A sign-in the Person is to be told of now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "harnesses/")]
pub struct Ending {
    /// The Account's ID.
    pub account: String,
    /// The Account's name.
    pub name: String,
    /// When the sign-in ends, in ms since the epoch.
    #[ts(type = "number")]
    pub ends: i64,
    pub word: Word,
}

/// The word a sign-in that ends at `ends` is due at `now`, if any: the
/// one of the stage it is in, so a machine first heard on its last day
/// says only that.
fn word(ends: i64, now: i64) -> Option<Word> {
    if now >= ends - DAY {
        Some(Word::Today)
    } else if now >= ends - AHEAD {
        Some(Word::Ahead)
    } else {
        None
    }
}

/// The sign-ins of `sign_ins` due a word at `now`, each named by
/// `named`: none of an Account it names none, as one not offered.
pub(super) fn due(
    sign_ins: &[AccountSignIn],
    named: impl Fn(&str) -> Option<String>,
    now: i64,
) -> Vec<Ending> {
    sign_ins
        .iter()
        .filter_map(|one| {
            let ends = one.ends?;
            Some(Ending {
                word: word(ends, now)?,
                name: named(&one.account)?,
                account: one.account.clone(),
                ends,
            })
        })
        .collect()
}

/// Keeps `due` as told, and gives back those not told before: each word
/// is given once. Words of sign-ins long ended are let go.
pub(crate) fn told(
    sql: &Connection,
    due: Vec<Ending>,
    now: i64,
) -> Result<Vec<Ending>, rusqlite::Error> {
    sql.execute(
        "DELETE FROM harnesses_words_ahead WHERE ends < ?1",
        [now - KEPT],
    )?;
    let mut keep = sql.prepare(
        "INSERT OR IGNORE INTO harnesses_words_ahead (account, ends, word) VALUES (?1, ?2, ?3)",
    )?;
    let mut new = Vec::new();
    for one in due {
        let word = match one.word {
            Word::Ahead => "ahead",
            Word::Today => "today",
        };
        if keep.execute((&one.account, one.ends, word))? == 1 {
            new.push(one);
        }
    }
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000 * DAY;

    fn ending(account: &str, ends: i64) -> AccountSignIn {
        AccountSignIn {
            account: account.into(),
            login: None,
            ends: Some(ends),
            was: None,
            copies: vec![],
        }
    }

    #[test]
    fn a_sign_in_is_told_of_five_days_ahead_and_on_its_day() {
        let named = |id: &str| (id != "off").then(|| id.to_uppercase());
        let sign_ins = [
            ending("far", NOW + 6 * DAY),
            ending("soon", NOW + 5 * DAY),
            ending("day", NOW + DAY / 2),
            ending("gone", NOW - DAY),
            ending("off", NOW),
            AccountSignIn {
                ends: None,
                ..ending("none", 0)
            },
        ];
        let words: Vec<_> = due(&sign_ins, named, NOW)
            .into_iter()
            .map(|one| (one.name, one.word))
            .collect();
        assert_eq!(
            words,
            [
                ("SOON".into(), Word::Ahead),
                ("DAY".into(), Word::Today),
                ("GONE".into(), Word::Today),
            ]
        );
    }

    #[test]
    fn each_word_is_given_once_and_a_new_sign_in_is_told_again() {
        let sql = Connection::open_in_memory().unwrap();
        sql.execute(TABLE, []).unwrap();
        let named = |id: &str| Some(id.to_owned());
        let ask = |sign_ins: &[AccountSignIn], now| {
            told(&sql, due(sign_ins, named, now), now)
                .unwrap()
                .into_iter()
                .map(|one| one.word)
                .collect::<Vec<_>>()
        };
        let ends = NOW + 4 * DAY;
        assert_eq!(ask(&[ending("a", ends)], NOW), [Word::Ahead]);
        assert!(ask(&[ending("a", ends)], NOW + DAY).is_empty());
        assert_eq!(ask(&[ending("a", ends)], ends - DAY / 2), [Word::Today]);
        assert!(ask(&[ending("a", ends)], ends + DAY).is_empty());
        // Signed in again, it ends later, and is told of then.
        let again = ends + 30 * DAY;
        assert!(ask(&[ending("a", again)], ends + DAY).is_empty());
        assert_eq!(ask(&[ending("a", again)], again - 3 * DAY), [Word::Ahead]);
    }
}
