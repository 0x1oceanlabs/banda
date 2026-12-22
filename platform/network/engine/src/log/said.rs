//! What a machine says of itself in the network's log, and how much of it
//! is read: its logins and its doors.

use super::BODY_MOST;
use serde::{Deserialize, Serialize};

/// A login a machine says it holds (ADR 0174, decision 1): who, at which
/// Harness, and what its Account there is called and drawn as; never a
/// token, a folder or when it ends.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct SaidLogin {
    /// The Harness, as `claude`.
    pub harness: String,
    /// The account as the vendor names it.
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// What its Account is called on that machine, and the letters of
    /// its emblem there.
    pub name: String,
    #[serde(default)]
    pub mark: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub colour: u8,
    /// When the Person gave it this name and icon, in ms since the epoch,
    /// on whichever machine they did: the latest is its name on every
    /// machine (ADR 0174, decision 5). 0 for one never named on purpose,
    /// which is no machine's to follow.
    #[serde(default)]
    pub named_at: i64,
}

/// The most logins a machine says: more are not read.
pub(crate) const LOGINS_MOST: usize = 12;

/// The most text the logins a machine says take, so their entry stays
/// under [`BODY_MOST`] with its signature's room.
const LOGINS_TEXT_MOST: usize = BODY_MOST / 2;

/// The logins of `logins` a machine may say, each once, in their order:
/// [`LOGINS_MOST`] at most, and while their text fits
/// [`LOGINS_TEXT_MOST`].
pub(crate) fn logins_said(logins: Vec<SaidLogin>) -> Vec<SaidLogin> {
    let mut said: Vec<SaidLogin> = Vec::new();
    let mut text = 0;
    for login in logins {
        let again = |one: &SaidLogin| one.harness == login.harness && one.id == login.id;
        let long = serde_json::to_string(&login).map_or(usize::MAX, |one| one.len());
        if said.len() < LOGINS_MOST && !said.iter().any(again) && text + long <= LOGINS_TEXT_MOST {
            text += long;
            said.push(login);
        }
    }
    said
}

/// A login's Harness, ID and address.
type Who<'a> = (&'a str, &'a str, Option<&'a str>);

/// What makes a machine say its logins again: who they are, and what the
/// Person called each and when (ADR 0174, decision 5). The letters and
/// the colour follow from the machine's other Accounts, and say nothing
/// anew by themselves.
pub(crate) fn news(logins: &[SaidLogin]) -> Vec<(Who<'_>, &str, Option<&str>, i64)> {
    let mut news: Vec<_> = (logins.iter())
        .map(|one| {
            let login = (&*one.harness, &*one.id, one.email.as_deref());
            (login, &*one.name, one.icon.as_deref(), one.named_at)
        })
        .collect();
    news.sort();
    news
}

/// The most doors a machine says: more are not read.
pub(crate) const DOORS_MOST: usize = 8;

/// The doors of `doors` a machine may say, each once, in their order: an
/// https address with no path, and [`DOORS_MOST`] at most.
pub(crate) fn doors_said(doors: Vec<String>) -> Vec<String> {
    let mut said: Vec<String> = Vec::new();
    for door in doors {
        if said.len() < DOORS_MOST && crate::door_host(&door).is_some() && !said.contains(&door) {
            said.push(door);
        }
    }
    said
}
