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

use crate::model::TaskStep;
use crate::model::{
    ArcsUnread, EmptyProject, ListedThread, Listing, Scope, TaskCard, ThreadId, ThreadList,
    WaitsOn, Went,
};
use crate::rules::message::own_thread;
use crate::rules::message::{ANOTHER, machine_said};
use crate::store;
use crate::{counts, plans};
use banda_kernel::{
    AgentId, Call, Code, Error, ModuleProject, PersonId, ProjectId, Refusal, decode,
};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use ts_rs::TS;

/// What `away` calls the other machines, where none was asked.
const OTHERS: &str = "the other machines";

/// What `away` and `partly` call this machine.
pub const HERE: &str = "this machine";

/// What a Task waits `on`, in a line, at `now`: "#595, 4 h: every check
/// passed". How long and not since when, as who reads it may be in another
/// zone; and not of a time or a call, whose label says when.
fn waits_on(on: &WaitsOn, now: i64) -> String {
    let since = on.since_here().filter(|_| !on.on_clock());
    let long = since.and_then(|since| crate::times::lasted(now - since));
    let long = long.map(|it| format!(", {it}")).unwrap_or_default();
    let stands = on.stands.as_ref().map(|it| format!(": {it}"));
    format!("{}{long}{}", on.label, stands.unwrap_or_default())
}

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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[ts(export, export_to = "agents/")]
pub struct CardsOf {
    /// Only the Tasks that wait for their Person, all of them.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default)]
    pub waits: bool,
    /// Only that Task (#3447).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<ThreadId>,
    /// Only the Tasks that Task's Agent started: those it leads.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<ThreadId>,
    /// Asked for the latest, a Project with no Task says its ID and name
    /// in place of no card, so it is found; an engine from before does not.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub named: bool,
}

impl CardsOf {
    /// Whether it names Tasks: one, or those one started.
    pub fn chosen(&self) -> bool {
        self.task.is_some() || self.started.is_some()
    }

    /// Whether it asks for all of some Tasks, which no count of the
    /// latest cuts: those that wait, or those it names.
    pub fn all(&self) -> bool {
        self.waits || self.chosen()
    }

    /// Whether it keeps `task`, which `parent`'s Agent started: every
    /// Task where it names none.
    pub fn keeps(&self, task: ThreadId, parent: Option<ThreadId>) -> bool {
        let named = self.task.is_some_and(|only| only == task);
        let led = self.started.is_some() && self.started == parent;
        !self.chosen() || named || led
    }
}

/// Whether `listing` asks for cards, by `short` or as the Tasks one
/// started, which come as cards too; refused where what it names does
/// not go together.
pub fn asked_short(listing: &Listing) -> Result<bool, Refusal> {
    let short = listing.short || listing.started;
    let alone =
        !short && !listing.waits && listing.limit.is_none() && listing.scope == Scope::Project;
    let refused = if listing.task.is_some() && !short && !alone {
        "`task` alone reads one Task's row as the list has it; with `short`, its card, with `scope` too."
    } else if listing.task.is_some() && listing.started {
        "`task` names one Task, `started` those you started: give one of the two."
    } else {
        return Ok(short);
    };
    Err(Refusal::invalid(refused))
}

/// Which cards `listing` asks for, of `agent`, who asks: `started` is an
/// Agent's, the Tasks its own Task started.
pub fn asked(
    sql: &Connection,
    listing: &Listing,
    agent: Option<AgentId>,
) -> Result<CardsOf, Error> {
    let started = match (listing.started, agent) {
        (false, _) => None,
        (true, Some(agent)) => Some(own_thread(store::thread_of(sql, agent)?)?),
        (true, None) => {
            let none = "`started` is an Agent's: the Tasks its own Task started.";
            return Err(Refusal::invalid(none).into());
        }
    };
    let short = listing.short || listing.started;
    Ok(CardsOf {
        waits: listing.waits,
        task: listing.task.filter(|_| short),
        started,
        named: false,
    })
}

/// Read from `null` too, as an engine from before `waits` asks.
impl<'de> Deserialize<'de> for CardsOf {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Default, Deserialize)]
        struct Given {
            #[serde(default)]
            waits: bool,
            #[serde(default)]
            task: Option<ThreadId>,
            #[serde(default)]
            started: Option<ThreadId>,
            #[serde(default)]
            named: bool,
        }
        let given = Option::<Given>::deserialize(deserializer)?.unwrap_or_default();
        Ok(CardsOf {
            waits: given.waits,
            task: given.task,
            started: given.started,
            named: given.named,
        })
    }
}

/// What `cards` answers: the latest, as every engine does, or, asked
/// with `waits` or for Tasks it names, those, saying what it sorted out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export, export_to = "agents/")]
pub enum Cards {
    Waiting(WaitingCards),
    Latest(Vec<TaskCard>),
}

/// The Tasks of a Project that were asked for, the latest first: those
/// that wait for their Person, those named, or those named that wait; or,
/// asked `named` with no Task to give, none, and the Project itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct WaitingCards {
    /// It sorted out what waits, asked to.
    pub waits: bool,
    pub cards: Vec<TaskCard>,
    /// It had more than [`WAITING`], and gave the latest.
    pub cut: bool,
    /// It kept only the Tasks asked for by name, asked to: an engine
    /// from before does not, and says no such word.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chosen: bool,
    /// The Project, asked `named` where it has no Task but archived ones,
    /// but in No Project; in an answer a window of before reads too.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty: Option<EmptyProject>,
}

/// `threads`, the Tasks of `project`, as their cards, the latest of those
/// not archived, at `now`; one whose Plan waits for its Person is theirs
/// once seen, where `holds` (`counts::counted`). With `waits`, only those
/// that wait, the latest [`WAITING`], saying whether more did; else the
/// latest [`CARDS`] and every pinned one. Asked for Tasks it names
/// (`asked.task`, `asked.started`), only those, cut as what waits is;
/// one archived has no card, named or not: `tasks` with `task` alone
/// reads its row.
pub fn of(
    project: &ModuleProject,
    threads: &[ListedThread],
    (now, holds): (i64, bool),
    asked: CardsOf,
) -> Cards {
    let (id, name) = (project.id(), project.name());
    let waits = asked.waits;
    let kept = (threads.iter())
        .filter(|task| !task.is_archived() && asked.keeps(task.thread.id, task.parent));
    let card = |task: &ListedThread| {
        let steps = &task.thread.plan;
        let (waiting, doing) = (plans::waits(steps), plans::now(steps));
        let line = |step: Option<&TaskStep>| step.map(|step| step.text.clone());
        TaskCard {
            task: task.thread.id,
            title: counts::shown_title(task).to_owned(),
            project: id,
            project_name: name.clone(),
            harness: task.thread.harness.clone(),
            stands: counts::counted(task, now, holds),
            asks: (task.asking.iter())
                .find(|question| question.ask)
                .map(|question| question.item),
            turn: task.latest.as_ref().map(|latest| latest.turn),
            plan: line(plans::stands(steps)),
            now: line(doing),
            next: line(plans::next(steps)),
            needs: waiting.and_then(|step| step.needs.clone()),
            waits_on: (task.waits.iter())
                .filter(|on| on.holds())
                .map(|on| waits_on(on, now))
                .collect(),
            quiet: task.latest.as_ref().is_some_and(|turn| turn.quiet),
            parent: task.parent,
            updated_at: task.thread.updated_at,
            machine: None,
            kind: task.thread.kind,
            unread: task.unread,
            main: task.thread.main,
            pinned: task.pinned,
        }
    };
    if !asked.all() {
        let mut kept: Vec<_> = kept.collect();
        cut(&mut kept, CARDS, |task| task.pinned.is_some());
        let cards: Vec<_> = kept.into_iter().map(card).collect();
        if asked.named && cards.is_empty() && !project.scratch() {
            let (project_name, machine) = (name, None);
            let empty = Some(EmptyProject {
                project: id,
                project_name,
                machine,
            });
            let (waits, cut, chosen) = (false, false, false);
            return Cards::Waiting(WaitingCards {
                waits,
                cards,
                cut,
                chosen,
                empty,
            });
        }
        return Cards::Latest(cards);
    }
    // A card is made only for one asked for, and one more says a cut.
    let waiting =
        kept.filter(|task| !waits || counts::for_person(counts::counted(task, now, holds)));
    let mut cards: Vec<_> = waiting.take(WAITING + 1).map(card).collect();
    let cut = cards.len() > WAITING;
    cards.truncate(WAITING);
    Cards::Waiting(WaitingCards {
        waits,
        cards,
        cut,
        chosen: asked.chosen(),
        empty: None,
    })
}

impl Cards {
    /// Its cards, whichever it is: none for a Project with none.
    pub fn into_cards(self) -> Vec<TaskCard> {
        match self {
            Cards::Waiting(waiting) => waiting.cards,
            Cards::Latest(cards) => cards,
        }
    }

    /// Its cards, to change.
    fn each(&mut self) -> &mut [TaskCard] {
        match self {
            Cards::Waiting(waiting) => &mut waiting.cards,
            Cards::Latest(cards) => cards,
        }
    }

    /// Leaves on the cards of `arcs` only what finds them, as another
    /// Project's Agent is shown an Arc's (#5083, [`to_find`]).
    pub fn only_to_find(&mut self, arcs: &HashSet<ThreadId>) {
        for card in self.each() {
            if arcs.contains(&card.task) {
                to_find(card);
            }
        }
    }

    /// Says each card, or the Project with none, is on `machine`, as
    /// read from another machine.
    pub fn on(&mut self, machine: Option<String>) {
        (self.each().iter_mut()).for_each(|card| card.machine = machine.clone());
        if let Cards::Waiting(WaitingCards {
            empty: Some(empty), ..
        }) = self
        {
            empty.machine = machine;
        }
    }
}

/// Leaves on `card` what finds its Task and `send`s to it: none of its
/// Plan, what it waits on, its Question or its turn. An Arc hears its
/// Person's Projects, and those lines may say another's work. Each field
/// is named, so a new one is decided on here.
fn to_find(card: &mut TaskCard) {
    let TaskCard {
        plan,
        now,
        next,
        needs,
        waits_on,
        asks,
        turn,
        task: _,
        title: _,
        project: _,
        project_name: _,
        harness: _,
        stands: _,
        quiet: _,
        parent: _,
        updated_at: _,
        machine: _,
        kind: _,
        main: _,
        unread: _,
        pinned: _,
    } = card;
    (*plan, *now, *next, *needs) = (None, None, None, None);
    (*asks, *turn) = (None, None);
    waits_on.clear();
}

/// The cards of every other open Project, here and on the Person's other
/// machines, those Projects with no Task, and which machines did not
/// answer whole; none but with `scope: person`.
#[derive(Debug, Default)]
pub struct Found {
    pub cards: Vec<TaskCard>,
    pub empty: Vec<EmptyProject>,
    pub away: Vec<String>,
    pub partly: Vec<String>,
    pub withheld: bool,
}

/// The Tasks of every other open Project, of this machine and the others
/// of the Person's network, as cards, the latest first, those archived
/// left out: the latest [`CARDS`] and every pinned one, and the Projects
/// with no Task but No Project, as each says itself (`CardsOf::named`); or, with `waits`,
/// all that wait, or all of those `asked` names. Each Project makes its own (`agents.cards`), as
/// `read_everywhere` reaches them there; one that moves or changes its Apps
/// now, or is slow to answer, is left out. An Agent of a Project its Person has not trusted
/// gets none, as it is told of no turn of theirs
/// ([`crate::elsewhere::watched`]), and `withheld` says so: it writes to a
/// Task whose ID its Person gave it. `withheld` too where the kernel kept
/// it from the other machines, as one whose Task's beginner it does not
/// know (`ReadEverywhere::elsewhere`): it gets this machine's. Another
/// machine gives one whose Task is for a Person who is no member there
/// nothing. Between two Projects where either
/// Person holds or refuses the other's words by name, no card goes
/// ([`crate::elsewhere::named_out`]): the one asked refuses
/// ([`crate::elsewhere::reads_cards`]), and so gave nothing, and none
/// of one named so comes in here.
pub async fn everywhere(call: &Call, scope: Scope, asked: CardsOf) -> Found {
    let waits = asked.waits;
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
    // Each Project names itself where no cards mean no Task. An engine
    // from before `waits` (#3447) read nothing but `null`, so gives no
    // cards to this ask: every engine since 2026-12-14 reads it.
    let named = CardsOf {
        named: true,
        ..asked
    };
    let params = serde_json::to_value(named).unwrap_or(Value::Null);
    // Of a Project whose words this one's Person holds or refuses by name,
    // no card comes in; where that rule could not be read, none, and no
    // machine answered whole.
    let out = async {
        (here.read(crate::elsewhere::named_out).await)
            .inspect_err(|error| tracing::warn!(%error, "what this Project takes went unread"))
            .ok()
    };
    let (read, out) = tokio::join!(here.read_everywhere("cards", author, params), out);
    let shut = |project: &ProjectId| out.as_ref().is_none_or(|out| out.contains(project));
    // What one Project gave, and whether it is whole: one that gave none
    // (null) or amiss is not, nor one asked `waits` or for Tasks by name
    // that sent its latest, which is sorted here, nor one that had more
    // than it gave. What an engine from before did not sort out by name
    // is sorted here, whatever it sent.
    let read_one = |read: Value| {
        let mut empty = None;
        let (cards, whole) = match decode::<Cards>(read) {
            // One from before `chosen` sorted out none by name, and its
            // cards say no parent: what it started may be missing. One from
            // before `named` names no Project empty.
            Ok(Cards::Waiting(read)) => {
                empty = read.empty.filter(|one| !shut(&one.project));
                (read.cards, !read.cut && (read.chosen || !asked.chosen()))
            }
            Ok(Cards::Latest(cards)) if waits => (
                cards
                    .into_iter()
                    .filter(|card| counts::for_person(card.stands))
                    .collect(),
                false,
            ),
            Ok(Cards::Latest(cards)) => (cards, !asked.chosen()),
            Err(refusal) => {
                tracing::info!(%refusal, "a Project gave no cards");
                (Vec::new(), false)
            }
        };
        let kept = cards
            .into_iter()
            .filter(|card| !shut(&card.project) && asked.keeps(card.task, card.parent));
        (kept.collect::<Vec<_>>(), whole, empty)
    };
    // Each machine's, whole or not: this one's first, whose cards say no
    // machine; each of another says it, whatever that one said.
    let mut found = Found::default();
    match &read.elsewhere {
        Ok(_) => {}
        // Whether it may ask them was not read: the next may.
        Err(refused) if refused.code == Code::Busy => found.away.push(OTHERS.to_owned()),
        Err(_) => found.withheld = true,
    }
    let here = std::iter::once((None, Some(read.here)));
    let elsewhere = (read.elsewhere.into_iter().flatten())
        .map(|one| (Some(machine_named(one.machine)), one.read));
    for (machine, answers) in here.chain(elsewhere) {
        let name = || machine.clone().unwrap_or_else(|| HERE.to_owned());
        let Some(answers) = answers else {
            found.away.push(name());
            continue;
        };
        // Of another machine, by the name it gives itself, else the network's.
        let said = |own: Option<String>| match &machine {
            Some(machine) => Some(machine_said(own).unwrap_or_else(|| machine.clone())),
            None => own,
        };
        let mut whole = out.is_some();
        for (cards, all, empty) in answers.into_iter().map(read_one) {
            whole &= all;
            if let Some(mut empty) = empty {
                empty.machine = said(empty.machine);
                found.empty.push(empty);
            }
            for mut card in cards {
                card.machine = said(card.machine);
                found.cards.push(card);
            }
        }
        if !whole && asked.all() {
            found.partly.push(name());
        }
    }
    found
        .cards
        .sort_by_key(|card| std::cmp::Reverse(card.updated_at));
    if !asked.all() {
        cut(&mut found.cards, CARDS, |card| card.pinned.is_some());
    }
    // By name, so a cut keeps the same ones each time.
    (found.empty).sort_by(|a, b| a.project_name.cmp(&b.project_name));
    found.empty.truncate(CARDS);
    found
}

/// What `tasks` answers: this Project's Tasks and cards, read at `at`,
/// with the cards of the Person's other Projects and machines, each cut at
/// the listing's limit but for those pinned. `cards`: this Project's, as
/// `asked` kept them, which the other Projects are asked the same;
/// `reader`, whose marks they were read with.
pub async fn list(
    call: &Call,
    listing: &Listing,
    at: i64,
    mut threads: Vec<ListedThread>,
    went: Vec<Went>,
    (arcs, reader): (ArcsUnread, Option<PersonId>),
    (mut cards, asked): (Vec<TaskCard>, CardsOf),
) -> ThreadList {
    let mut found = everywhere(call, listing.scope, asked).await;
    if let Some(limit) = listing.limit.map(usize::from) {
        cut(&mut threads, limit, |task| task.pinned.is_some());
        cut(&mut cards, limit, |card| card.pinned.is_some());
        cut(&mut found.cards, limit, |card| card.pinned.is_some());
        found.empty.truncate(limit);
    }
    ThreadList {
        at,
        threads,
        went,
        cards,
        elsewhere: found.cards,
        empty: found.empty,
        away: found.away,
        partly: found.partly,
        withheld: found.withheld,
        arcs,
        reader,
        rows: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_card_says_how_long_a_wait_is_and_how_its_subject_stands() {
        const HOUR: i64 = 3_600_000;
        let mut on = WaitsOn {
            source: "pulls".into(),
            label: "#7".into(),
            since: 1,
            ..Default::default()
        };
        assert_eq!(waits_on(&on, 4 * HOUR + 1), "#7, 4 h");
        on.stands = Some("every check passed".into());
        assert_eq!(waits_on(&on, 4 * HOUR + 1), "#7, 4 h: every check passed");
        assert_eq!(on.clone().shared().stands, None);
        // A time says when it comes itself.
        on = WaitsOn {
            source: crate::waits::TIME.into(),
            label: "09:00 every day".into(),
            since: 1,
            ..Default::default()
        };
        assert_eq!(waits_on(&on, 4 * HOUR + 1), "09:00 every day");
    }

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
            chosen: false,
            empty: None,
        });
        let sent = serde_json::to_value(&waiting).unwrap();
        assert_eq!(sent, json!({ "waits": true, "cards": [], "cut": false }));
        assert_eq!(serde_json::from_value::<Cards>(sent).unwrap(), waiting);
    }

    /// Asked `named`, a Project with no Task says itself in place of no
    /// card; an engine from before answers its bare list, which reads as
    /// cards and no Project with none.
    #[test]
    fn a_project_with_no_task_names_itself_and_one_from_before_names_none() {
        let asked: CardsOf = serde_json::from_value(json!({ "named": true })).unwrap();
        assert!(asked.named && !asked.all());
        let project = ProjectId::new();
        let empty = json!({ "project": project, "project_name": "site" });
        let named = json!({ "waits": false, "cards": [], "cut": false, "empty": empty });
        let read = serde_json::from_value::<Cards>(named).unwrap();
        let Cards::Waiting(WaitingCards {
            empty: Some(empty), ..
        }) = read
        else {
            panic!("{read:?}")
        };
        assert_eq!(
            (empty.project, empty.project_name.as_str()),
            (project, "site")
        );
        let before = serde_json::from_value::<Cards>(json!([])).unwrap();
        assert_eq!(before, Cards::Latest(Vec::new()));
    }
}
