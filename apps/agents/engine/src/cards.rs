//! What an Agent finds of its Person's other Tasks (ADR 0166, decision 4):
//! each Project's Tasks as short cards, read at every open Project of this
//! machine and of the Person's other machines, all at once. With `waits`,
//! only those that wait for their Person, all of them: what Arc answers
//! "what waits for me?" with (#2748, #3071). Whether one waits is
//! `counts::counted`'s, as the bar counts it: no second rule.
//!
//! "Nothing waits" holds only where every machine answered whole. So the
//! list names the machines that gave nothing (`away`), and those that
//! answered without saying they sorted out what waits (`partly`): an
//! engine from before `waits`, which sends its 50 latest, or one that had
//! more waiting than [`WAITING`].

use crate::counts;
use crate::model::{ArcsUnread, ListedThread, Listing, Scope, TaskCard, ThreadList, Went};
use crate::rules::message::{ANOTHER, machine_said};
use banda_kernel::{Call, ModuleProject, decode};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

/// What `away` and `partly` call this machine.
pub const HERE: &str = "this machine";

/// A machine of the network by `name`, as the cards say machines.
fn machine_named(name: String) -> String {
    machine_said(Some(name)).unwrap_or_else(|| ANOTHER.to_owned())
}

/// How many cards an Agent gets at most, the latest: it reads them all,
/// and each Task in No Project is a Project of its own.
pub const CARDS: usize = 50;

/// The latest `n` of `list`, the latest first, and every pinned one
/// besides, in its place: the latest and a `limit` cut no Task its Person
/// pinned (#3279); what waits keeps its own cut, which says so.
fn cut<T>(list: &mut Vec<T>, n: usize, pinned: impl Fn(&T) -> bool) {
    let mut at = 0;
    list.retain(|one| {
        at += 1;
        at <= n || pinned(one)
    });
}

/// How many cards that wait a Project gives at most: more than a Person
/// leaves waiting, so none is cut but by a Project gone wild.
pub const WAITING: usize = 500;

/// What `cards` takes.
#[derive(Clone, Copy, Debug, Default, Serialize, TS, JsonSchema)]
#[ts(export, export_to = "agents/")]
pub struct CardsOf {
    /// Only the Tasks that wait for their Person, all of them.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default)]
    pub waits: bool,
}

/// Read from `null` too, as an engine from before `waits` asks.
impl<'de> Deserialize<'de> for CardsOf {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Default, Deserialize)]
        struct Given {
            #[serde(default)]
            waits: bool,
        }
        let given = Option::<Given>::deserialize(deserializer)?.unwrap_or_default();
        Ok(CardsOf { waits: given.waits })
    }
}

/// What `cards` answers: the latest, as every engine does, or, asked
/// with `waits`, what waits, saying so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export, export_to = "agents/")]
pub enum Cards {
    Waiting(WaitingCards),
    Latest(Vec<TaskCard>),
}

/// A Project's Tasks that wait for their Person, the latest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct WaitingCards {
    /// Always true: it says the Project sorted out what waits.
    pub waits: bool,
    pub cards: Vec<TaskCard>,
    /// It had more than [`WAITING`], and gave the latest.
    pub cut: bool,
}

/// `threads`, the Tasks of `project`, as their cards, the latest of those
/// not archived, at `now`; one whose Plan waits for its Person is theirs
/// once seen, where `holds` (`counts::counted`). With `waits`, only those
/// that wait, the latest [`WAITING`], saying whether more did; else the
/// latest [`CARDS`] and every pinned one.
pub fn of(
    project: &ModuleProject,
    threads: &[ListedThread],
    (now, holds): (i64, bool),
    waits: bool,
) -> Cards {
    let (id, name) = (project.id(), project.name());
    let kept = threads.iter().filter(|task| !task.is_archived());
    let card = |task: &ListedThread| {
        let plan = crate::plans::stands(&task.thread.plan);
        TaskCard {
            task: task.thread.id,
            title: counts::shown_title(task).to_owned(),
            project: id,
            project_name: name.clone(),
            harness: task.thread.harness.clone(),
            stands: counts::counted(task, now, holds),
            plan: plan.map(|step| step.text.clone()),
            updated_at: task.thread.updated_at,
            machine: None,
            kind: task.thread.kind,
            unread: task.unread,
            main: task.thread.main,
            pinned: task.pinned,
        }
    };
    if !waits {
        let mut kept: Vec<_> = kept.collect();
        cut(&mut kept, CARDS, |task| task.pinned.is_some());
        return Cards::Latest(kept.into_iter().map(card).collect());
    }
    // A card is made only for one that waits, and one more says a cut.
    let waiting = kept.filter(|task| counts::for_person(counts::counted(task, now, holds)));
    let mut cards: Vec<_> = waiting.take(WAITING + 1).map(card).collect();
    let cut = cards.len() > WAITING;
    cards.truncate(WAITING);
    Cards::Waiting(WaitingCards {
        waits: true,
        cards,
        cut,
    })
}

impl Cards {
    /// Its cards, whichever it is.
    pub fn cards_mut(&mut self) -> &mut Vec<TaskCard> {
        match self {
            Cards::Waiting(waiting) => &mut waiting.cards,
            Cards::Latest(cards) => cards,
        }
    }
}

/// The cards of every other open Project, here and on the Person's other
/// machines, and which machines did not answer whole; none but with
/// `scope: person`.
#[derive(Debug, Default)]
pub struct Found {
    pub cards: Vec<TaskCard>,
    pub away: Vec<String>,
    pub partly: Vec<String>,
    pub withheld: bool,
}

/// The Tasks of every other open Project, of this machine and the others
/// of the Person's network, as cards, the latest first, those archived
/// left out: the latest [`CARDS`] and every pinned one, or, with `waits`,
/// all that wait. Each Project makes its own (`agents.cards`), as
/// `read_everywhere` reaches them there; one that moves or changes its Apps
/// now, or is slow to answer, is left out. An Agent of a Project its Person has not trusted
/// gets none, as it is told of no turn of theirs
/// ([`crate::elsewhere::watched`]), and `withheld` says so: it writes to a
/// Task whose ID its Person gave it.
pub async fn everywhere(call: &Call, scope: Scope, waits: bool) -> Found {
    let (here, author) = (call.project(), call.participant());
    if scope == Scope::Project {
        return Found::default();
    }
    if crate::elsewhere::untrusted_agent(call) {
        return Found {
            withheld: true,
            ..Found::default()
        };
    }
    let params = if waits {
        json!({ "waits": true })
    } else {
        Value::Null
    };
    let read = here.read_everywhere("cards", author, params).await;
    // What one Project gave, and whether it is whole: one that gave none
    // (null) or amiss is not, nor one asked `waits` that sent its latest,
    // which is sorted here, nor one that had more than it gave.
    let read_one = |read: Value| match decode::<Cards>(read) {
        Ok(Cards::Waiting(read)) => (read.cards, !read.cut),
        Ok(Cards::Latest(cards)) if waits => (
            cards
                .into_iter()
                .filter(|card| counts::for_person(card.stands))
                .collect(),
            false,
        ),
        Ok(Cards::Latest(cards)) => (cards, true),
        Err(refusal) => {
            tracing::info!(%refusal, "a Project gave no cards");
            (Vec::new(), false)
        }
    };
    // Each machine's, whole or not: this one's first, whose cards say no
    // machine; each of another says it, whatever that one said.
    let mut found = Found::default();
    let here = std::iter::once((None, Some(read.here)));
    let elsewhere =
        (read.elsewhere.into_iter()).map(|one| (Some(machine_named(one.machine)), one.read));
    for (machine, answers) in here.chain(elsewhere) {
        let name = || machine.clone().unwrap_or_else(|| HERE.to_owned());
        let Some(answers) = answers else {
            found.away.push(name());
            continue;
        };
        let mut whole = true;
        for (cards, all) in answers.into_iter().map(read_one) {
            whole &= all;
            for mut card in cards {
                if let Some(machine) = &machine {
                    card.machine = Some(machine_said(card.machine).unwrap_or(machine.clone()));
                }
                found.cards.push(card);
            }
        }
        if !whole && waits {
            found.partly.push(name());
        }
    }
    found
        .cards
        .sort_by_key(|card| std::cmp::Reverse(card.updated_at));
    if !waits {
        cut(&mut found.cards, CARDS, |card| card.pinned.is_some());
    }
    found
}

/// What `tasks` answers: this Project's Tasks and cards, read at `at`,
/// with the cards of the Person's other Projects and machines, each cut at
/// the listing's limit but for those pinned.
pub async fn list(
    call: &Call,
    listing: &Listing,
    at: i64,
    mut threads: Vec<ListedThread>,
    went: Vec<Went>,
    arcs: ArcsUnread,
    mut cards: Vec<TaskCard>,
) -> ThreadList {
    let mut found = everywhere(call, listing.scope, listing.waits).await;
    if let Some(limit) = listing.limit.map(usize::from) {
        cut(&mut threads, limit, |task| task.pinned.is_some());
        cut(&mut cards, limit, |card| card.pinned.is_some());
        cut(&mut found.cards, limit, |card| card.pinned.is_some());
    }
    ThreadList {
        at,
        threads,
        went,
        cards,
        elsewhere: found.cards,
        away: found.away,
        partly: found.partly,
        withheld: found.withheld,
        arcs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An engine from before `waits` and this one read each other: it asks
    /// with nothing and gets the list it always did, and its list reads
    /// here as one that sorted out nothing.
    #[test]
    fn an_older_engine_and_this_one_read_each_others_cards() {
        let asked: CardsOf = serde_json::from_value(Value::Null).unwrap();
        assert!(!asked.waits);
        let asked: CardsOf = serde_json::from_value(json!({ "waits": true })).unwrap();
        assert!(asked.waits);
        let latest = serde_json::to_value(Cards::Latest(Vec::new())).unwrap();
        assert_eq!(latest, json!([]));
        let read: Cards = serde_json::from_value(latest).unwrap();
        assert_eq!(read, Cards::Latest(Vec::new()));
        let waiting = Cards::Waiting(WaitingCards {
            waits: true,
            cards: Vec::new(),
            cut: false,
        });
        let sent = serde_json::to_value(&waiting).unwrap();
        assert_eq!(sent, json!({ "waits": true, "cards": [], "cut": false }));
        assert_eq!(serde_json::from_value::<Cards>(sent).unwrap(), waiting);
    }
}
