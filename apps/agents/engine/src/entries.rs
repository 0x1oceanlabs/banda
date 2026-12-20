//! A Task as an Agent reads it (`agents.entries`, its tool `read`): its
//! entries in few words, the latest page of them, so a long Task does not
//! fill its reader's context (#331). A message comes with its text; a
//! call with its title, how it stands and how much it holds, never with
//! what it holds; a thought not at all. A long message keeps its start
//! and its end. `before` reads the page before ([`page`]), and `entry`
//! one entry whole, its long texts shortened the same way ([`whole`]).
//!
//! `agents.task` answers the Task as the window draws it, whole or in
//! pages of all each entry holds (`pages.rs`); this is the same Task for
//! a reader that pays for every character.

use crate::model::{ArcOf, TaskKind};
use crate::model::{
    Body, Crew, CrewId, CrewState, FromTask, Input, IssueState, Item, ItemId, PlanStep,
    QuestionState, SentBody, Subagent, SubagentId, SubagentState, ThreadId, ThreadSummary,
    ToolContent, ToolKind, ToolStatus, TurnId, TurnState, TurnView,
};
use crate::own_asks;
use crate::rules::title::one_line;
use crate::{elsewhere, starters, store, wakes};
use banda_kernel::{AgentId, Call, ModuleProject, Participant, ProjectId, Refusal, Right};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What `read` is asked: a Task, and which of its entries.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "agents/")]
pub struct EntriesAsk {
    /// The Task's ID, as `tasks` lists it.
    #[serde(alias = "thread")]
    pub task: ThreadId,
    /// An answer's `earlier`: the page before it.
    #[serde(default)]
    #[ts(optional)]
    pub before: Option<ItemId>,
    /// An entry's `id`, to read it whole in place of a page: a call with
    /// what it holds and what its command printed, a long message's middle.
    #[serde(default)]
    #[ts(optional)]
    pub entry: Option<ItemId>,
    /// Its Project, if not yours: an Arc reads one it hears.
    #[serde(default)]
    #[ts(optional)]
    pub project: Option<ProjectId>,
}

/// What an Arc's engine asks of another Project as its Agent reads a Task
/// there (`agents.entries_for`, ADR 0207, decision 1): the Arc that reads,
/// of the Project the call comes from, and what `read` asked. Its ids
/// alone: no words of either Task cross with it.
#[derive(Clone, Debug, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "agents/")]
pub struct ReadFor {
    pub arc: ThreadId,
    pub task: ThreadId,
    #[serde(default)]
    #[ts(optional)]
    pub before: Option<ItemId>,
    #[serde(default)]
    #[ts(optional)]
    pub entry: Option<ItemId>,
}

/// What `agents.entries` answers: the Task, and a page of its entries in
/// the order they came, or one entry whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct TaskEntries {
    /// The log position it is current at.
    #[ts(type = "number")]
    pub at: i64,
    pub task: ThreadSummary,
    /// The turns its entries here are of, in the order they were asked
    /// for: how each stands, and why it ended when that is worth saying.
    pub turns: Vec<TurnRead>,
    /// The entries, the latest last.
    pub entries: Vec<Entry>,
    /// More came before: what to pass as `before` to read it.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earlier: Option<ItemId>,
    /// The entry asked for by `entry`, whole.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whole: Option<Item>,
}

/// A turn, in few words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct TurnRead {
    pub id: TurnId,
    pub state: TurnState,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// One entry, in few words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Entry {
    pub id: ItemId,
    /// The turn it is of: for a message that asked for one, that turn.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<TurnId>,
    pub by: By,
    /// When it was written, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub at: i64,
    pub body: Said,
}

/// Who wrote an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum By {
    Person,
    /// The Task's own Agent.
    Agent,
    /// Another Task's Agent, which asked this one or answers it.
    AnotherAgent,
}

/// What an entry holds, in few words: each kind of [`Body`] but a
/// thought.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Said {
    Message {
        text: String,
        /// How many characters of its middle are left out, when it is
        /// long: `entry` reads it whole.
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        left_out: Option<u32>,
        /// How many images it carries.
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        images: Option<u32>,
        /// It answers what this Task's Agent asked another Task's.
        #[ts(as = "Option<bool>", optional)]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        answers: bool,
        /// Another Task's Agent tells it, and waits for no reply.
        #[ts(as = "Option<bool>", optional)]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        tells: bool,
        /// The Task of another Project whose Agent wrote it.
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        from: Option<Box<FromTask>>,
    },
    Tool {
        /// On one line: a long one keeps its start and its end.
        title: String,
        tool: ToolKind,
        status: ToolStatus,
        /// How many characters `entry` reads more: what it holds, what
        /// its command printed, and what its title leaves out.
        holds: u32,
    },
    Plan {
        steps: Vec<PlanStep>,
    },
    Question {
        title: String,
        /// The answers it offers, by their names.
        choices: Vec<String>,
        /// The one its Agent would choose.
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        pick: Option<String>,
        /// What it is about, a long one's start and end.
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        about: Option<String>,
        state: QuestionState,
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        answer: Option<String>,
        /// The plan the Agent asks to carry out, a long one's start and
        /// end.
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        plan: Option<String>,
        /// What each answer means.
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        note: Option<String>,
        /// It has a form, which `entry` reads with what was filled in.
        #[ts(as = "Option<bool>", optional)]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        form: bool,
    },
    Notice {
        text: String,
    },
    Moved {
        from: String,
        to: String,
        /// What else changed of who runs it (#3529).
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        changed: Option<crate::model::Changed>,
    },
    Visual {
        title: String,
    },
    Issue {
        title: String,
        state: IssueState,
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
    /// Where a sub-agent started: what its parent calls it, what it is
    /// for, and how it stands.
    Subagent {
        subagent: SubagentId,
        title: String,
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        role: Option<String>,
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        state: Option<SubagentState>,
    },
    Messaged {
        subagent: SubagentId,
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
    /// What this Task's Agent asked or told another Task, and how it
    /// stands (ADR 0166, decision 11).
    Sent {
        #[serde(flatten)]
        sent: SentBody,
    },
    /// Where a Crew started: its script's name, and how it stands.
    Crew {
        crew: CrewId,
        title: String,
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        state: Option<CrewState>,
    },
}

/// A Task as its store holds it, for [`page`].
pub struct Kept {
    pub task: ThreadSummary,
    /// The Agent at work in it.
    pub agent: Option<AgentId>,
    pub items: Vec<Item>,
    pub turns: Vec<TurnView>,
    pub subagents: Vec<Subagent>,
    pub crews: Vec<Crew>,
}

/// How many characters a page holds at most, each entry counted with
/// what it costs beside its text; its latest entry comes whatever it
/// holds.
const PAGE: usize = 24_000;

/// What an entry costs a page beside its text, in characters: its IDs,
/// its time and its fields' names.
const ENTRY: usize = 200;

/// How many characters of a text a page keeps: longer, it keeps its start
/// and its end.
const TEXT: usize = 4_000;

/// How many characters a title keeps on a page.
const TITLE: usize = 200;

/// How many characters of text an entry read whole keeps, over all its
/// texts, and the least each of them keeps once that is spent.
const WHOLE: usize = 40_000;
const LEAST: usize = 400;

/// One entry of the Task whole, its long texts shortened.
pub fn whole(at: i64, task: ThreadSummary, turns: &[TurnView], mut entry: Item) -> TaskEntries {
    let turn = entry.turn.or_else(|| asked(turns, entry.id));
    shorten(&mut entry.body);
    TaskEntries {
        at,
        task,
        turns: turns_of(turns, turn.into_iter()),
        entries: Vec::new(),
        earlier: None,
        whole: Some(entry),
    }
}

/// A page of the Task's entries: those before `before`, or its latest.
pub fn page(at: i64, kept: Kept, before: Option<ItemId>) -> Result<TaskEntries, Refusal> {
    let Kept { items, turns, .. } = &kept;
    let until = match before {
        Some(before) => (items.iter().position(|item| item.id == before)).ok_or_else(missing)?,
        None => items.len(),
    };
    // From the latest back, while the page has room: the first entry that
    // has none is where more came before.
    let mut entries: Vec<Entry> = Vec::new();
    let mut room = PAGE;
    let mut earlier = None;
    for item in items[..until].iter().rev() {
        let Some(body) = said(&item.body, &kept) else {
            continue;
        };
        let size = ENTRY + size(&body);
        if size > room && !entries.is_empty() {
            earlier = entries.last().map(|entry| entry.id);
            break;
        }
        room = room.saturating_sub(size);
        entries.push(Entry {
            id: item.id,
            turn: item.turn.or_else(|| asked(turns, item.id)),
            by: match item.author {
                // No machine's word writes in a Thread (ADR 0182).
                Participant::Person(_) | Participant::Machine(_) => By::Person,
                Participant::Agent(agent) if kept.agent.is_none_or(|own| own == agent) => By::Agent,
                Participant::Agent(_) => By::AnotherAgent,
            },
            at: item.at,
            body,
        });
    }
    entries.reverse();
    let turns = turns_of(turns, entries.iter().filter_map(|entry| entry.turn));
    Ok(TaskEntries {
        at,
        task: kept.task,
        turns,
        entries,
        earlier,
        whole: None,
    })
}

/// `task` of `project`, as `read` gives it: a page, the latest or that
/// before `before`, or `entry` whole.
pub async fn read(
    project: &ModuleProject,
    task: ThreadId,
    before: Option<ItemId>,
    entry: Option<ItemId>,
) -> Result<TaskEntries, Refusal> {
    if entry.is_some() && before.is_some() {
        return Err(Refusal::invalid(
            "`entry` reads one entry and `before` a page: give one of them.",
        ));
    }
    let (at, read) = project
        .view(move |sql| {
            let Some(found) = store::thread(sql, task)? else {
                return Ok(None);
            };
            let turns = store::turns(sql, task)?;
            // One entry is one row; a page reads the Task's.
            if let Some(entry) = entry {
                let item = store::item(sql, entry)?.filter(|(of, _)| *of == task);
                return Ok(Some(Err((found, turns, item.map(|(_, item)| item)))));
            }
            Ok(Some(Ok(Kept {
                task: found,
                agent: store::agent_of(sql, task)?,
                items: store::items(sql, task)?,
                turns,
                subagents: store::subagents(sql, task)?,
                crews: store::crews(sql, task)?,
            })))
        })
        .await?;
    match read.ok_or_else(|| Refusal::not_found("There is no such Task."))? {
        Ok(kept) => page(at, kept, before),
        Err((task, turns, entry)) => Ok(whole(at, task, &turns, entry.ok_or_else(missing)?)),
    }
}

/// `read` of a Task of `to`, another Project, by an Arc's Agent (ADR 0207,
/// decision 1): asked there with no receipt, on this machine or another
/// of its Person's, as `pointed` asks (`ModuleProject::ask`). Refused any
/// other caller, an Arc of a Project not trusted, and one whose Person
/// holds or refuses `to`'s words by name.
pub async fn across(
    call: &Call,
    to: ProjectId,
    (task, before, entry): (ThreadId, Option<ItemId>, Option<ItemId>),
) -> Result<TaskEntries, Refusal> {
    let here = call.project();
    let agent = call.participant().agent();
    let (_, (arc, named)) = here
        .view(move |sql| Ok((wakes::reading(sql, agent)?, elsewhere::named(sql, to)?)))
        .await?;
    let (Some(agent), Some(arc)) = (agent, arc) else {
        return Err(Refusal::forbidden(ONLY_AN_ARC));
    };
    if !here.trusted() {
        let not = "This Project is not trusted: its Arc reads no Task of another.";
        return Err(Refusal::forbidden(not));
    }
    if named {
        let not = "Your Person holds or refuses that Project's words by name: its Tasks are \
                   not read here.";
        return Err(Refusal::forbidden(not));
    }
    let asked = ReadFor {
        arc,
        task,
        before,
        entry,
    };
    let params = serde_json::to_value(asked).map_err(|_| Refusal::internal())?;
    let read = here
        .ask(to, "entries_for", Participant::Agent(agent), params)
        .await;
    let read = read.map_err(|refused| {
        if refused == banda_kernel::no_project() {
            Refusal::conflict("That Project is on a machine not reached now, or is gone.")
        } else if refused.unknown.is_some() {
            Refusal::conflict(
                "That Project's machine, as `tasks` names it, runs a Banda older than this read: \
                 update Banda there.",
            )
        } else {
            refused
        }
    })?;
    banda_kernel::decode(read)
}

/// The refusal for an Agent that reads another Project's Task and is no
/// Arc there.
const ONLY_AN_ARC: &str = "Only an Arc reads a Task of another Project, of those it hears (ADR 0207). Ask that Task with \
     `send`, or wait for it with `wait`.";

/// What this Project answers `entries_for` (ADR 0207, decision 1): a Task
/// of it, read for the Arc `ask` names, of the Project the call comes
/// from. Only while this Project is trusted, its Person takes that one's
/// words (`elsewhere::reads_cards`), they may read here, and that Arc is
/// theirs and hears this Project, as that Project says it now; and only a
/// Task that works for them and is no Arc. It writes nothing, marks
/// nothing seen, and reads a call's printed output to no one.
pub async fn for_arc(call: &Call, ask: ReadFor) -> Result<TaskEntries, Refusal> {
    let here = call.project();
    let (Some(from), Some(agent)) = (call.delivered_from(), call.participant().agent()) else {
        return Err(Refusal::forbidden(
            "Only another Project's Arc asks this, by its engine: read a Task here with `read`.",
        ));
    };
    if !here.trusted() {
        let not = "That Project is not trusted: no Arc reads its Tasks.";
        return Err(Refusal::forbidden(not));
    }
    elsewhere::reads_cards(call).await?;
    let person = call.own(Right::Read).await?;
    let hears = |hears: &Option<Vec<ProjectId>>| {
        hears
            .as_ref()
            .is_none_or(|hears| hears.contains(&here.id()))
    };
    // Asked of the Arc's Project, not read from what wakes keep: what it
    // hears is as its Person set it now.
    let arcs = here.ask(
        from,
        "arcs",
        Participant::Agent(agent),
        serde_json::json!({}),
    );
    let arcs: Vec<ArcOf> = banda_kernel::decode(arcs.await?)?;
    if !arcs
        .iter()
        .any(|arc| arc.task == ask.arc && hears(&arc.hears))
    {
        return Err(Refusal::forbidden(
            "Only an Arc of your Person that hears this Project reads its Tasks (ADR 0207).",
        ));
    }
    let task = ask.task;
    let (_, theirs) = here
        .view(move |sql| {
            let arc = store::thread(sql, task)?.is_some_and(|task| task.kind == TaskKind::Arc);
            Ok(!arc && starters::own(sql, task, Some(person))?)
        })
        .await?;
    if !theirs {
        return Err(Refusal::forbidden(
            "Only a Task that works for your Person, and is no Arc, is read from another Project.",
        ));
    }
    let read = read(here, ask.task, ask.before, ask.entry).await?;
    if read
        .whole
        .as_ref()
        .is_some_and(|item| !matches!(item.body, Body::Message { .. }))
    {
        return Err(Refusal::forbidden(
            "Only a message or a reply is read whole from another Project: a call's printed \
             output stays there. Ask that Task with `send`.",
        ));
    }
    Ok(read)
}

/// The refusal for an entry the Task has not.
pub fn missing() -> Refusal {
    Refusal::not_found("This Task has no such entry.")
}

/// The turn the message `item` asked for: a message names none itself.
fn asked(turns: &[TurnView], item: ItemId) -> Option<TurnId> {
    (turns.iter().find(|turn| turn.message == item)).map(|turn| turn.id)
}

/// The turns `of` names, in the Task's order, each once.
fn turns_of(turns: &[TurnView], of: impl Iterator<Item = TurnId>) -> Vec<TurnRead> {
    let of: Vec<TurnId> = of.collect();
    let read = |turn: &TurnView| TurnRead {
        id: turn.id,
        state: turn.state,
        reason: turn.reason.clone(),
    };
    (turns.iter().filter(|turn| of.contains(&turn.id)))
        .map(read)
        .collect()
}

/// An entry's body in few words; none for a thought. Each kind of entry
/// is decided here, so a new one does not compile until it is.
fn said(body: &Body, kept: &Kept) -> Option<Said> {
    Some(match body {
        Body::Thought { .. } => return None,
        Body::Message {
            text,
            images,
            answers,
            tells,
            from,
            ..
        } => {
            let (text, left_out) = middle_out(text, TEXT);
            Said::Message {
                text,
                left_out,
                images: (!images.is_empty()).then_some(count(images.len())),
                answers: *answers,
                tells: *tells,
                from: from.clone(),
            }
        }
        Body::Tool {
            title,
            tool,
            status,
            content,
            output,
            ..
        } => {
            let (title, left_out) = title_line(title, TITLE);
            let holds = content.iter().map(held).sum::<usize>()
                + output.as_ref().map_or(0, |output| chars(&output.text));
            Said::Tool {
                title,
                tool: *tool,
                status: *status,
                holds: count(holds + left_out),
            }
        }
        Body::Plan { steps } => Said::Plan {
            steps: steps.clone(),
        },
        Body::Question {
            title,
            choices,
            state,
            answer,
            plan,
            note,
            form,
            app,
            about,
            values,
            ..
        } => {
            let fields = form.as_deref().unwrap_or_default();
            // One asked with `ask` offers its form's answers: its choices
            // are the buttons that send it (ADR 0191).
            let (choices, pick, answer) = match own_asks::offered(app.as_deref(), fields) {
                Some(offered) => {
                    let said = |answer| own_asks::said(fields, answer, values.as_ref());
                    (offered.answers, offered.pick, answer.as_deref().map(said))
                }
                None => {
                    let names = choices.iter().map(|choice| choice.name.clone());
                    (names.collect(), None, answer.clone())
                }
            };
            Said::Question {
                title: title_line(title, TEXT).0,
                choices,
                pick,
                about: about.as_deref().map(|about| middle_out(about, TEXT).0),
                state: *state,
                answer,
                plan: plan.as_deref().map(|plan| middle_out(plan, TEXT).0),
                note: note.clone(),
                form: form.is_some(),
            }
        }
        // An Agent reads what its Agent was told, the Memory's folder too.
        Body::Notice { .. } => Said::Notice {
            text: middle_out(crate::notices::agent_reads(body).unwrap_or_default(), TEXT).0,
        },
        Body::Moved {
            from, to, changed, ..
        } => Said::Moved {
            from: from.clone(),
            to: to.clone(),
            changed: Some((**changed).clone()).filter(|c| !c.is_empty()),
        },
        Body::Visual { title, .. } => Said::Visual {
            title: title.clone(),
        },
        Body::Issue {
            title, state, url, ..
        } => Said::Issue {
            title: title.clone(),
            state: *state,
            url: url.clone(),
        },
        Body::Subagent { subagent } => {
            let record = kept.subagents.iter().find(|one| one.id == *subagent);
            Said::Subagent {
                subagent: *subagent,
                title: record.map_or_else(String::new, |one| title_line(&one.title, TITLE).0),
                role: record.and_then(|one| one.role.clone()),
                state: record.map(|one| one.state),
            }
        }
        Body::Messaged { subagent, text } => Said::Messaged {
            subagent: *subagent,
            text: text.as_deref().map(|text| middle_out(text, TEXT).0),
        },
        Body::Sent { sent } => Said::Sent {
            sent: SentBody {
                text: middle_out(&sent.text, TEXT).0,
                ..sent.clone()
            },
        },
        Body::Crew { crew } => {
            let record = kept.crews.iter().find(|one| one.id == *crew);
            Said::Crew {
                crew: *crew,
                title: record.map_or_else(String::new, |one| title_line(&one.title, TITLE).0),
                state: record.map(|one| one.state),
            }
        }
    })
}

/// How many characters of text an entry adds to a page.
fn size(said: &Said) -> usize {
    let of = |text: &Option<String>| text.as_deref().map_or(0, chars);
    match said {
        Said::Message { text, .. } | Said::Notice { text } => chars(text),
        Said::Tool { title, .. }
        | Said::Visual { title }
        | Said::Issue { title, .. }
        | Said::Subagent { title, .. }
        | Said::Crew { title, .. } => chars(title),
        Said::Plan { steps } => steps.iter().map(|step| chars(&step.text)).sum(),
        Said::Question {
            title,
            choices,
            answer,
            plan,
            note,
            about,
            ..
        } => {
            let choices: usize = choices.iter().map(|choice| chars(choice)).sum();
            chars(title) + choices + of(answer) + of(plan) + of(note) + of(about)
        }
        Said::Messaged { text, .. } => of(text),
        Said::Sent { sent } => chars(&sent.to.title) + chars(&sent.text),
        Said::Moved { from, to, changed } => {
            // Its names, and a few words for its mode and session.
            let named = changed.iter().flat_map(|c| {
                let was = [&c.model, &c.machine].into_iter().flatten();
                was.flat_map(|w| [&w.from, &w.to])
                    .chain(&c.missing)
                    .chain(&c.instead)
            });
            let words = if changed.is_some() { 24 } else { 0 };
            chars(from) + chars(to) + named.map(|n| chars(n)).sum::<usize>() + words
        }
    }
}

/// How many characters a call's content holds.
fn held(content: &ToolContent) -> usize {
    match content {
        ToolContent::Text { text } => chars(text),
        ToolContent::Diff { old, new, .. } => old.as_deref().map_or(0, chars) + chars(new),
        ToolContent::Image { .. } | ToolContent::Terminal => 0,
    }
}

/// Shortens the texts of an entry read whole, so that together they keep
/// [`WHOLE`] characters: each in its order takes what is left of that,
/// and [`LEAST`] once it is spent, so a call with many long diffs still
/// shows a little of each.
fn shorten(body: &mut Body) {
    let mut left = WHOLE;
    let mut cut = |text: &mut String| {
        *text = middle_out(text, left.max(LEAST)).0;
        left = left.saturating_sub(chars(text));
    };
    match body {
        Body::Message { text, .. } | Body::Thought { text } => cut(text),
        Body::Notice { text, agent } => {
            cut(text);
            agent.iter_mut().for_each(&mut cut);
        }
        Body::Tool {
            content, output, ..
        } => {
            // What its command printed first: it is what a reader asks
            // a call for.
            output.iter_mut().for_each(|output| cut(&mut output.text));
            for one in content {
                match one {
                    ToolContent::Text { text } => cut(text),
                    ToolContent::Diff { old, new, .. } => {
                        cut(new);
                        old.iter_mut().for_each(&mut cut);
                    }
                    ToolContent::Image { .. } | ToolContent::Terminal => {}
                }
            }
        }
        Body::Plan { steps } => steps.iter_mut().for_each(|step| cut(&mut step.text)),
        Body::Question {
            plan, about, form, ..
        } => {
            plan.iter_mut().for_each(&mut cut);
            about.iter_mut().for_each(&mut cut);
            for field in form.iter_mut().flatten() {
                if let Input::Choice { choices, .. } = &mut field.input {
                    let looks = choices.iter_mut().filter_map(|row| row.preview.as_mut());
                    looks.for_each(&mut cut);
                }
            }
        }
        Body::Issue { body, .. } => cut(body),
        Body::Messaged { text, .. } => text.iter_mut().for_each(cut),
        Body::Sent { sent } => cut(&mut sent.text),
        Body::Moved { .. } | Body::Visual { .. } | Body::Subagent { .. } | Body::Crew { .. } => {}
    }
}

fn chars(text: &str) -> usize {
    text.chars().count()
}

fn count(size: usize) -> u32 {
    u32::try_from(size).unwrap_or(u32::MAX)
}

/// The start and the end of a `text` longer than `most` characters, three
/// quarters and a quarter of `most`, and how many characters between
/// them are left out; none for a text that fits.
fn ends(text: &str, most: usize) -> Option<(&str, &str, usize)> {
    let all = chars(text);
    if all <= most {
        return None;
    }
    let (head, tail) = (most - most / 4, most / 4);
    let at = |nth: usize| {
        text.char_indices()
            .nth(nth)
            .map_or(text.len(), |(at, _)| at)
    };
    Some((&text[..at(head)], &text[at(all - tail)..], all - most))
}

/// `text` in `most` characters at most: longer, its start and its end
/// with a line between them that says how many characters are left out,
/// which is the count it answers too.
fn middle_out(text: &str, most: usize) -> (String, Option<u32>) {
    match ends(text, most) {
        None => (text.to_owned(), None),
        Some((start, end, left_out)) => (
            format!("{start}\n[… {left_out} characters left out …]\n{end}"),
            Some(count(left_out)),
        ),
    }
}

/// `text` on one line, in `most` characters at most: longer, its start
/// and its end with `…` between them, and how many characters are left
/// out.
fn title_line(text: &str, most: usize) -> (String, usize) {
    let line = one_line(text);
    match ends(&line, most) {
        None => (line, 0),
        Some((start, end, left_out)) => (format!("{start} … {end}"), left_out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_text_is_whole_and_a_long_one_keeps_its_start_and_its_end() {
        assert_eq!(middle_out("привіт", 6), ("привіт".to_owned(), None));
        let long: String = ('a'..='z').cycle().take(100).collect();
        let (text, left_out) = middle_out(&long, 20);
        assert_eq!(left_out, Some(80));
        assert_eq!(text, "abcdefghijklmno\n[… 80 characters left out …]\nrstuv");
        // Cut between characters, never inside one.
        let (text, left_out) = middle_out(&"ї".repeat(10), 4);
        assert_eq!(left_out, Some(6));
        assert!(text.starts_with("їїї\n") && text.ends_with("\nї"), "{text}");
    }

    #[test]
    fn a_title_stays_on_one_line() {
        assert_eq!(
            title_line("cargo test\n  -p banda", 40).0,
            "cargo test -p banda"
        );
        let (title, left_out) = title_line(&"ab ".repeat(40), 20);
        assert_eq!((title.as_str(), left_out), ("ab ab ab ab ab  … ab ab", 99));
    }

    #[test]
    fn an_entry_read_whole_keeps_so_much_text_over_all_it_holds() {
        let diff = |n: usize| ToolContent::Diff {
            path: format!("/work/{n}.rs"),
            old: Some("o".repeat(30_000)),
            new: "n".repeat(30_000),
        };
        let mut body = Body::Tool {
            about: None,
            title: "Edit thirty files".into(),
            tool: ToolKind::Edit,
            status: ToolStatus::Done,
            content: (0..30).map(diff).collect(),
            output: None,
            more: false,
        };
        shorten(&mut body);
        let Body::Tool { content, .. } = &body else {
            unreachable!()
        };
        let kept: usize = content.iter().map(held).sum();
        assert!(kept < WHOLE + 60 * (LEAST + 40), "{kept}");
        // Each still shows a little.
        assert!(content.iter().all(|one| held(one) > 2 * LEAST));
    }
}
