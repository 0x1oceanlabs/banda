//! What an Arc asked to be told of other Tasks (ADR 0220): `wait` with
//! `tasks`, by one of three words, and the same with `off`. An Arc's turn
//! opens on such news only while it asked for it; who carries it, and what
//! of it passes, is [`crate::wakes`]'.
//!
//! It is a row of `agents_waits` as every other, under the source [`TASKS`]:
//! its subject the word, or for another Project its ID. It lasts until its Agent
//! takes it off or its Person stops the Task waiting. No turn's end waits
//! for it, so the Arc that has it alone stands Open (`store::waits_on`).
//!
//! A Person's first Arc has every Task's from its start (ADR 0227), which the
//! core asks for with [`given`]. Every other begins with none.

use super::{FOR_GOOD, TASKS, keep, meant, off, own};
use crate::model::{TaskKind, ThreadId, WaitsOn};
use crate::notices::put;
use crate::rules::message::own_thread;
use crate::{starters, store};
use banda_kernel::{AgentId, Call, Error, Participant, ProjectId, Refusal, Tx};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::BTreeSet;
use ts_rs::TS;

// Which Tasks `wait` asks for: no doc of it, as each Agent would pay for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
#[serde(rename_all = "snake_case")]
pub enum TasksOf {
    Started,
    Project,
    Person,
}

/// The subjects of those that name no Project: of `project`, the Arc's own,
/// wherever it moves.
const STARTED: &str = "started";
const OWN: &str = "project";
const PERSON: &str = "person";

/// What a wake is news of, for what an Arc asked.
#[derive(Clone, Copy, Debug)]
pub enum News {
    /// A Task, and whether the Arc leads it, as its Agent started it or it was
    /// handed on to it: not said by an
    /// engine before ADR 0220, whose Task may be where the Arc hears it.
    Task { started: Option<bool> },
    /// An account near its limit: no one Task's, so of every Task alone.
    Limit,
}

/// The Project news is of, for an Arc.
#[derive(Clone, Copy, Debug)]
pub struct Of {
    project: ProjectId,
    /// It is the Arc's own.
    own: bool,
    /// The Arc hears it, as it may read it: its own always.
    hears: bool,
}

impl Of {
    /// `project`, for an Arc of the Project `home`, which `hears` it or not
    /// by what its Person named for it.
    pub fn new(project: ProjectId, home: ProjectId, hears: bool) -> Self {
        let own = project == home;
        Self {
            project,
            own,
            hears: hears || own,
        }
    }
}

/// Whether an Arc that asked for `subject` is told `news` of the Project
/// `of`.
pub fn covers(subject: &str, of: Of, news: News) -> bool {
    match (subject, news) {
        (PERSON, _) => of.hears,
        (STARTED, News::Task { started }) => started.unwrap_or(of.hears),
        (OWN, News::Task { .. }) => of.own,
        (project, News::Task { .. }) => of.hears && project == of.project.to_string(),
        (_, News::Limit) => false,
    }
}

/// Whether an Arc that asked for `subject` is told `news` of its own Project,
/// which it `hears` or not by what its Person named, only as it is its own.
pub fn only_as_own(subject: &str, project: ProjectId, hears: bool, news: News) -> bool {
    let told = |own| {
        let hears = hears || own;
        covers(
            subject,
            Of {
                project,
                own,
                hears,
            },
            news,
        )
    };
    told(true) && !told(false)
}

/// How its Agent takes off what it asked for as `subject`, as `wait` with
/// nothing asked says it.
pub(super) fn ends(subject: &str) -> String {
    match subject {
        STARTED | OWN | PERSON => format!("with `tasks: {subject}` and `off`"),
        project => format!("with `tasks: project`, `project: {project}` and `off`"),
    }
}

/// What `asked` says it meant to do as such news comes, each once, as
/// sentences for its Agent alone.
pub fn meant_by(asked: &[WaitsOn]) -> String {
    let words: BTreeSet<_> = asked.iter().map(|one| one.words.as_deref()).collect();
    words.into_iter().map(|to| meant(None, to)).collect()
}

/// What an Arc's Agent asks for: `which` Tasks, and of `project` where they
/// are a Project's and not its own's.
pub type Asks = (TasksOf, Option<ProjectId>);

/// The subject of `asks` by an Arc of Project `home`, and what it is called
/// where it shows.
fn named((which, project): Asks, home: ProjectId) -> (String, &'static str) {
    match (which, project.filter(|project| *project != home)) {
        // Another Project's name is that Project's to say.
        (TasksOf::Project, Some(other)) => (other.to_string(), "every Task of another Project"),
        _ => {
            let (subject, label) = own_named(which);
            (subject.to_owned(), label)
        }
    }
}

/// Of those that name no other Project.
fn own_named(which: TasksOf) -> (&'static str, &'static str) {
    match which {
        TasksOf::Started => (STARTED, LED),
        TasksOf::Person => (PERSON, EVERY),
        TasksOf::Project => (OWN, "every Task of its Project"),
    }
}

/// `agent`'s own Arc is told from now of the Tasks it `asks` for, to do what
/// `to` says at each, if it says. Refused to a Task that is no Arc, and for a
/// Project it does not hear.
pub async fn ask(
    call: &Call,
    agent: AgentId,
    asks: Asks,
    to: Option<String>,
) -> Result<super::Waiting, Refusal> {
    let (by, home) = (call.participant(), call.project().id());
    let (subject, label) = named(asks, home);
    let waits = call.command(move |tx| {
        let arc = own_thread(store::thread_of(tx.sql(), agent)?)?;
        may_ask(tx.sql(), arc, (asks.1, home))?;
        // Asked already, only what it means to do then may be new.
        give(tx, by, arc, (&subject, label))?;
        store::keep_words(tx.sql(), arc, (TASKS, &subject), to.as_deref())?;
        own::own(tx.sql(), arc)
    });
    waits.await
}

/// `agent`'s own Arc is told no more of the Tasks it `asks` to hear no more
/// of. Refused where it asked for none so.
pub async fn ask_no_more(
    call: &Call,
    agent: AgentId,
    asks: Asks,
) -> Result<super::Waiting, Refusal> {
    let (by, home) = (call.participant(), call.project().id());
    let (subject, _) = named(asks, home);
    let waits = call.command(move |tx| {
        let arc = own_thread(store::thread_of(tx.sql(), agent)?)?;
        // Its own Project, asked for by its ID before the Arc moved here.
        let before = (subject == OWN).then(|| home.to_string());
        let ended = off(tx, by, arc, |on| {
            !on.holds() && (on.subject == subject || Some(&on.subject) == before.as_ref())
        })?;
        if ended.is_empty() {
            return Err(Refusal::not_found("Your Task asked for no such news.").into());
        }
        own::own(tx.sql(), arc)
    });
    waits.await
}

/// Refuses a Task that is no Arc, which waits on one Task at a time, and a
/// `project` other than `home` that it does not hear.
fn may_ask(
    sql: &Connection,
    arc: ThreadId,
    (project, home): (Option<ProjectId>, ProjectId),
) -> Result<(), Error> {
    if !store::thread(sql, arc)?.is_some_and(|task| task.kind == TaskKind::Arc) {
        let only = "Only an Arc is told of other Tasks: wait on one with `task`.";
        return Err(Refusal::forbidden(only).into());
    }
    if let Some(project) = project.filter(|project| *project != home)
        && !starters::hears_project(sql, arc, project)?
    {
        let not = "Your Arc does not hear that Project: its Person says which it does.";
        return Err(Refusal::forbidden(not).into());
    }
    Ok(())
}

/// What the news of every Task its Person has is called where it shows.
const EVERY: &str = "every Task";

/// And of those it leads.
const LED: &str = "the Tasks this Arc leads";

/// Keeps that `arc` is told of `subject`'s Tasks, called `label`; whether it
/// was not before.
fn give(
    tx: &mut Tx<'_>,
    by: Participant,
    arc: ThreadId,
    (subject, label): (&str, &str),
) -> Result<bool, Error> {
    let asked = store::asked_tasks(tx.sql(), arc)?;
    if asked.iter().any(|on| on.subject == subject) {
        return Ok(false);
    }
    let on = (TASKS, subject, Some(label));
    keep(tx, by, arc, on, Some((0, FOR_GOOD)), None).map(|_| true)
}

/// `arc` is told of `which` Tasks from now, of its own Project where that is
/// what they are, as `by`, its Person, starts their first (ADR 0227, decision
/// 4) or hands it that (decision 8); whether it was not before. From then on
/// it is as if its Agent had asked: it takes it off, and Banda never gives it
/// by itself again.
pub fn given(
    tx: &mut Tx<'_>,
    by: Participant,
    arc: ThreadId,
    which: TasksOf,
) -> Result<bool, Error> {
    give(tx, by, arc, own_named(which))
}

/// `task` is an Arc no more: it is told of no other Task, so nothing of it
/// is left where only an Arc has it.
pub fn no_arc(tx: &mut Tx<'_>, by: Participant, task: ThreadId) -> Result<(), Error> {
    off(tx, by, task, |on| !on.holds()).map(drop)
}

/// Tells each Arc there was before an Arc asked for this, but the one main then,
/// that it is told no more by itself: once, as the engine starts.
pub fn untold(tx: &mut Tx<'_>) -> Result<(), Error> {
    for arc in store::take_untold(tx.sql())? {
        let Some(agent) = store::agent_of(tx.sql(), arc)? else {
            continue;
        };
        let says = "This Arc is told of your other Tasks no more by itself: only of those its \
                    Agent asks for.";
        let reads = "From now on other Tasks open no turn of this Arc by themselves. Ask for the \
                     news your work needs: `wait` with `tasks`, `started` for the Tasks you \
                     started, `project` for one Project's, `person` for every Task.";
        put(
            tx,
            Participant::Agent(agent),
            arc,
            says,
            Some(reads.into()),
            None,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_word_covers_its_own_tasks_and_a_limit_every_task_alone() {
        let (heard, other) = (ProjectId::new(), ProjectId::new());
        let home = ProjectId::new();
        let told = |subject: &str, of, news| covers(subject, Of::new(of, home, of == heard), news);
        let task = |started| News::Task { started };
        // The Tasks it started, wherever they are; one an engine before says
        // nothing of may be, where it could start one.
        assert!(told(STARTED, other, task(Some(true))));
        assert!(!told(STARTED, heard, task(Some(false))));
        assert!(told(STARTED, heard, task(None)));
        assert!(!told(STARTED, other, task(None)));
        // A Project's, while it hears it.
        assert!(told(&heard.to_string(), heard, task(Some(false))));
        assert!(!told(&other.to_string(), other, task(Some(true))));
        assert!(!told(&other.to_string(), heard, task(Some(true))));
        // Its own, which it hears whatever its Person named.
        assert!(told(OWN, home, task(Some(false))));
        assert!(!told(OWN, heard, task(Some(true))));
        assert!(told(PERSON, home, task(Some(false))));
        // Every Task of the Projects it hears, and an account's limit.
        assert!(told(PERSON, heard, task(Some(false))));
        assert!(!told(PERSON, other, task(Some(true))));
        assert!(told(PERSON, heard, News::Limit));
        assert!(!told(STARTED, heard, News::Limit));
        assert!(!told(&heard.to_string(), heard, News::Limit));
        // As its own alone: not what it leads, nor hears by name.
        let own = |subject, hears| only_as_own(subject, home, hears, task(Some(true)));
        assert!(own(OWN, true) && own(PERSON, false));
        assert!(!own(PERSON, true) && !own(STARTED, false));
    }
}
