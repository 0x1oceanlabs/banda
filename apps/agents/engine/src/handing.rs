//! What an Arc leads, handed on (ADR 0227, decision 8): who leads a Task
//! goes from one Arc to another ([`hand_on`]), and being told of those,
//! or of every Task, is given by its Person to an Arc they pick ([`hear`]).
//! The window asks for both as an Arc goes.
//!
//! Who started a Task never changes, nor whose it is with it: who leads it is
//! kept beside (`store::lead_of`), and is who started it until it is handed
//! on. What wakes an Arc and what a list says read that alone.

use crate::model::{ArcOf, Fact, TaskKind, ThreadId};
use crate::starters::By;
use crate::waits::tasks::TasksOf;
use crate::wakes::Known;
use crate::{elsewhere, emit, notices, starters, store, waits, wakes};
use banda_kernel::{
    AgentId, Call, Error, ModuleProject, Participant, PersonId, ProjectId, Refusal, Right,
    Undelivered,
};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use ts_rs::TS;

/// How old what is known of the Arcs may be as a Task is handed on: its
/// Person sees them as they are now, and a line names the one picked.
const JUST: Duration = Duration::from_secs(5);

/// What `agents.hand_on` is asked: a Task, and the Arc that leads it from
/// now.
#[derive(Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct HandOn {
    task: ThreadId,
    /// An Arc of the same Person, in any Project, on any machine of theirs.
    to: ThreadId,
    /// The Task's Project, where an Agent names one of another than its own:
    /// its engine carries it there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    project: Option<ProjectId>,
}

impl crate::Agents {
    pub(crate) async fn hear(&self, call: Call, ask: Hear) -> Result<(), Refusal> {
        hear(&call, ask).await
    }
}

/// Has `to` lead the Task from now, as its Person asks, or the Agent of the
/// Arc that leads it. The Task goes on, and a line in it says who leads it.
/// One `to` leads already stays as it is. None goes to an Arc whose machine
/// is away, nor to one nothing would wake for it.
pub async fn hand_on(
    call: &Call,
    (author, by): (Participant, By),
    known: &Known,
    ask: HandOn,
) -> Result<(), Refusal> {
    let project = call.project();
    let from = call.delivered_from();
    let HandOn {
        task,
        to,
        project: of,
    } = ask;
    if let Some(there) = of.filter(|of| *of != project.id()) {
        let params = serde_json::json!(HandOn {
            task,
            to,
            project: None
        });
        let id = call.command_id()?;
        let carried = project.deliver(there, id, "hand_on", author, None, params);
        return match carried.await {
            Ok(_) => Ok(()),
            Err(Undelivered::Refused(refused)) => Err(refused),
            Err(Undelivered::Held(older)) => Err(Refusal::conflict(older.words())),
        };
    }
    let here = project.clone();
    let (agent, person) = project.read(move |sql| led(sql, &here, by, task)).await?;
    let find = |arcs: &[ArcOf], arc| arcs.iter().find(|one| one.task == arc).cloned();
    let open = |arcs: &[ArcOf]| find(arcs, to).filter(|arc| !arc.archived);
    let told = |arc: &ArcOf| wakes::hears_what_it_leads(arc, project.id());
    let mut arcs = known.of(project, agent, person, JUST).await;
    if !open(&arcs).is_some_and(|arc| told(&arc)) {
        // One made, brought back, or given the news since they were read.
        known.forget();
        arcs = known.of(project, agent, person, JUST).await;
    }
    let Some(arc) = open(&arcs) else {
        return Err(Refusal::conflict(
            "There is no such Arc of this Task's Person that Banda reaches now.",
        ));
    };
    if !told(&arc) {
        return Err(Refusal::conflict(
            "That Arc did not ask to be told of the Tasks it leads, so it would hear nothing \
             of this one: its Agent asks with `wait` and `tasks`, `started`.",
        ));
    }
    let here = project.clone();
    call.command(move |tx| {
        // As it is now: it may have gone, or been made an Arc, meanwhile.
        led(tx.sql(), &here, by, task)?;
        // Its words come not in here, nor does a lead it changes.
        if let Some(from) = from
            && elsewhere::named(tx.sql(), from)?
        {
            let not = "This Project's Person lets no word of yours in.";
            return Err(Refusal::forbidden(not).into());
        }
        let lead = store::lead_of(tx.sql(), task)?;
        // Its Person, and the Agent of the Arc that leads it.
        let leads = (lead.and_then(|lead| find(&arcs, lead)?.agent)).map(Participant::Agent);
        if !matches!(author, Participant::Person(_)) && leads != Some(author) {
            let only = "An Agent hands on only a Task its own Arc leads.";
            return Err(Refusal::forbidden(only).into());
        }
        if lead == Some(to) {
            return Ok(());
        }
        // Nothing would ever wake it for this Task (`wakes::to_arcs`).
        if arc.project != here.id() {
            if store::arc_talk::carries(tx.sql(), task)? {
                let not = "This Task has an Arc's talk in it, so only an Arc of its own Project \
                           leads it.";
                return Err(Refusal::conflict(not).into());
            }
            if elsewhere::named(tx.sql(), arc.project)? {
                let not = "This Task's Project lets no word of that Arc's Project in, so that \
                           Arc would hear nothing of it.";
                return Err(Refusal::conflict(not).into());
            }
        }
        let now = tx.now();
        store::set_lead(tx.sql(), task, to, now)?;
        emit(
            tx,
            author,
            task,
            &Fact::ThreadLed {
                thread: task,
                lead: to,
            },
        )?;
        let name = arc.title.as_deref().unwrap_or("Another Arc");
        let says = format!("{name} leads this Task now.");
        let reads = format!(
            "The Arc {to} of Project {}, called “{name}”, leads this Task now. What you would \
             have told the one that led it, tell this one.",
            arc.project
        );
        notices::put(tx, author, task, &says, Some(reads), None)
    })
    .await
}

/// The Agent of `task` and the Person it acts for, who `by` is: refused for
/// an Arc, which none leads, for a side chat, and to another Person.
fn led(
    sql: &Connection,
    project: &ModuleProject,
    by: By,
    task: ThreadId,
) -> Result<(AgentId, PersonId), Error> {
    let none = || Refusal::not_found("There is no such Task.");
    let kind = store::thread(sql, task)?.ok_or_else(none)?.kind;
    let agent = store::agent_of(sql, task)?.ok_or_else(none)?;
    if kind == TaskKind::Arc {
        return Err(Refusal::conflict("No Arc leads another.").into());
    }
    if store::sides::of(sql, task)?.is_some() {
        return Err(none().into());
    }
    if let Some(person) = by.person
        && starters::of_another(sql, project, task, person)?.is_some()
    {
        return Err(Refusal::forbidden("Only its own Person hands a Task on.").into());
    }
    Ok((agent, starters::acts_for(sql, task)?.unwrap_or(by.owner)))
}

/// What `agents.hear` is asked: an Arc, and which Tasks it is told of.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Hear {
    task: ThreadId,
    /// `person`, every Task; `started`, those it leads.
    tasks: TasksOf,
}

/// Has an Arc told of `tasks` from now, as its Person hands it them. It
/// widens what wakes its Agent, as making an Arc does, so it is theirs alone,
/// with `Trust`. Of the Projects it hears nothing changes. One told so
/// already stays as it is.
async fn hear(call: &Call, Hear { task, tasks }: Hear) -> Result<(), Refusal> {
    let (author, project) = (call.participant(), call.project().clone());
    let Participant::Person(person) = author else {
        return Err(Refusal::forbidden(
            "Only your Person hands an Arc this: ask for it with `wait` and `tasks`.",
        ));
    };
    let (which, its, yours) = match tasks {
        TasksOf::Person => ("person", "every Task", "every Task"),
        TasksOf::Started => ("started", "the Tasks it leads", "the Tasks you lead"),
        TasksOf::Project => {
            return Err(Refusal::invalid("An Arc is handed `person` or `started`."));
        }
    };
    call.allowed(Right::Trust).await?;
    if !project.trusted() {
        return Err(Refusal::conflict(
            "Nothing wakes an Arc of a Project not trusted.",
        ));
    }
    call.command(move |tx| {
        starters::own_arc(tx.sql(), &project, task, person)?;
        if !waits::tasks::given(tx, author, task, tasks)? {
            return Ok(());
        }
        let says = format!("Told of {its} from now, as its Person handed it that.");
        let reads = format!(
            "Your Person handed you the work of another Arc: you are told of {yours} from now. \
             `tasks` shows how they stand now. Take the news off with `wait`, `tasks: {which}` \
             and `off`, where it is not your work.",
        );
        notices::put(tx, author, task, &says, Some(reads), None)
    })
    .await
}
