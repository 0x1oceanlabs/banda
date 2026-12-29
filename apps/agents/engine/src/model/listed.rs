//! A Task's row in a list, and the part of it that is the Task's, the
//! same for every reader, as `thread.listed` says it (P4-5). Kept apart
//! from `model.rs` for its size; the model's, as the rest.

use super::{
    AgentId, Archived, Asking, ChangedLines, CrewBrief, CrewEnded, DoingNow, Hears, Later,
    LatestTurn, Ring, Stands, Subagents, TaskCan, ThreadId, ThreadSummary, TurnId, WaitsOn,
};
use banda_kernel::PersonId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A Thread as a list shows it: what it is, and where its work stands. A
/// list follows it from the Thread's facts; what that means to a Person,
/// such as "needs you", is the window's to say (ADR 0005, decision 8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct ListedThread {
    /// Whether the Task is in Plan mode, independent of its steps (ADR 0206).
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plan_mode: bool,
    #[serde(flatten)]
    pub thread: ThreadSummary,
    /// Its Agent: the author of what it writes into other Threads.
    pub agent: AgentId,
    /// The Thread that leads it: whose Agent started it through Banda (ADR
    /// 0019), as whose child it stands (ADR 0098, decision 24), or the Arc
    /// it was handed on to since (ADR 0227, decision 8). None for one its
    /// Person started and handed to none, and for a fork.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<ThreadId>,
    /// Its latest turn that began. None has yet.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest: Option<LatestTurn>,
    /// Whether a turn a Person opened, by a message or an answer, or one
    /// that goes on with a turn that failed, is on its way: it waits, and
    /// starts with no word of theirs. Until it begins, neither a step of its
    /// Plan that waits (#5322) nor that failure (#5609) calls them.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub starting: bool,
    /// Its Questions that wait for an answer, the first asked first.
    #[serde(default)]
    pub asking: Vec<Asking>,
    /// The start of the latest message sent into it: what it was last asked
    /// to do. A list shows its first line.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// What it waits on (ADR 0159), the first set first: news of each is
    /// told its Agent. With nothing that calls its Person, it stands
    /// Waits on (ADR 0168).
    #[ts(as = "Option<Vec<WaitsOn>>", optional)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits: Vec<WaitsOn>,
    /// The reader's own latest Later (ADR 0074; #3425), asleep or woken.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub later: Option<Later>,
    /// The latest of its turns that ended which the Person who reads the
    /// list saw (ADR 0096; their own, #3425). It moves forward only; none until they see one, and none
    /// again once they mark it unread or a rewind takes that turn out.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<TurnId>,
    /// How it reaches the Person who reads the list as its turn ends or
    /// it asks (`rings.rs`, #3425): it calls them, stays unread for them,
    /// or, as they never wrote in it, nothing, its latest turn read as
    /// `seen`. Left out while it calls.
    #[ts(optional, as = "Option<Ring>")]
    #[serde(default, skip_serializing_if = "Ring::rings")]
    pub rung: Ring,
    /// Of an Arc, how many messages its Agent wrote its Person in the
    /// turns after `seen` (ADR 0187, decision 8, `store::unread`); left
    /// out at 0, and for any other Task.
    #[ts(optional, as = "Option<u32>")]
    #[serde(default, skip_serializing_if = "super::unread_none")]
    pub unread: u32,
    /// Of an Arc of the Person who calls, what it hears, always said, so a
    /// window has it while its machine is away (#3912). Left out for any
    /// other Task, for an Arc not known to be theirs, and by an engine from
    /// before.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hears: Option<Hears>,
    /// Of an Arc, its place among its Person's, compared as text, the lowest
    /// first (ADR 0227; `agents.place_arc`). Left out for any other Task,
    /// and by an engine from before.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// Of an Arc of another Person than the one who calls, whose it is
    /// (#5370): a window keeps it apart from the caller's own and names
    /// them by `members.list`. Left out for the caller's own, for the
    /// owner for one whose Person this machine never had, for any other
    /// Task, and by an engine from before, whose every Arc a window
    /// takes for the caller's.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<PersonId>,
    /// When its Person archived it (ADR 0096), for everyone in it, unless
    /// one brought it back or put it off since, or something happened in
    /// it. An older engine leaves the mark then, so it is archived only
    /// while it neither works nor asks and `updated_at <= archived.at`,
    /// both the host's times.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<Archived>,
    /// When the reader archived it for themselves alone (#3425), if so.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<Archived>,
    /// When the reader pinned it, in the host's milliseconds (#3205,
    /// `marks::pin`; #3425): the window keeps Pinned in this order. Left out
    /// when it is not pinned.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<i64>,
    /// What it does while a turn of its runs (ADR 0099, decision 11):
    /// only its host's memory holds it, and `agents.doing` says each
    /// change.
    #[serde(flatten)]
    pub now: DoingNow,
    /// How many lines its latest turn that ended changed, with its
    /// sub-agents' edits, kept as it ended: the card's "+38 −9" (ADR 0098,
    /// decision 8). None when that turn changed no line, or ended before
    /// turns kept it; while another runs, it is still the one before's.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_lines: Option<ChangedLines>,
    /// Its direct sub-agents, while it works and one of them works or
    /// failed since its latest turn began (ADR 0103, decision 10): the
    /// card's line 2 and the Mark's red satellite. None otherwise.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subagents: Option<Subagents>,
    /// Its Crew at work, after its turn too (ADR 0103, decision 10): line
    /// 2's "Crew audit-routes · Fix 4/7". None while none works.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crew: Option<CrewBrief>,
    /// The Crew its latest turn went on from, once it ended (ADR 0103,
    /// decision 33): what its call says, "Crew audit-routes finished · 2
    /// failed". None for a turn that went on from none.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crew_ended: Option<CrewEnded>,
    /// Where it stands for its Person and what of it calls them, as the
    /// engine says it at the time it was listed (ADR 0169): `thread.stands`
    /// says each change after. None from an engine that does not say it.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands: Option<Stands>,
    /// What the Person who reads the list may do with it, as its commands
    /// would decide it at the time it was listed (P1-11,
    /// `ListedThread::can`). None for an Agent that reads it, and from an
    /// engine that does not say it.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can: Option<TaskCan>,
    /// Whether the Person who reads the list holds the right those
    /// commands ask (`Manage`): where they do, each `thread.stands` says
    /// what they may do with it once it moved. None as `can` is.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manages: Option<bool>,
}

impl ListedThread {
    /// Whether the Thread works: its latest turn runs, or a direct
    /// sub-agent or a Crew of it works on after that turn ended (ADR 0103,
    /// decision 19). The list, the Mark, the bar and the sound all read it so.
    pub fn works(&self) -> bool {
        let runs = (self.latest.as_ref()).is_some_and(|latest| latest.state.running());
        let lanes = self.subagents.as_ref().is_some_and(|subs| subs.working > 0);
        runs || lanes || self.crew.is_some()
    }

    /// The row with only what is the Task's, the same for every reader, as
    /// `thread.listed` says it (P4-5): its reader's own parts left out,
    /// their marks, how it reaches them, an Arc's unread count and whose it
    /// is where it is another's, where it
    /// stands for them and what they may do with it, what its Agent meant
    /// to do as a wait ends, which only its Person reads (#3446), and what
    /// it does now, which `agents.doing` says. Each field is named, so one
    /// added is put on one side or the other.
    pub fn shared(self) -> ListedThread {
        let ListedThread {
            plan_mode,
            thread,
            agent,
            parent,
            latest,
            starting,
            asking,
            message,
            waits,
            later: _,
            seen: _,
            rung: _,
            unread: _,
            hears: _,
            place,
            of: _,
            archived,
            hidden: _,
            pinned: _,
            now: _,
            changed_lines,
            subagents,
            crew,
            crew_ended,
            stands: _,
            can: _,
            manages: _,
        } = self;
        ListedThread {
            plan_mode,
            thread,
            agent,
            parent,
            latest,
            starting,
            asking,
            message,
            waits: waits.into_iter().map(WaitsOn::shared).collect(),
            later: None,
            seen: None,
            rung: Ring::default(),
            unread: 0,
            hears: None,
            place,
            of: None,
            archived,
            hidden: None,
            pinned: None,
            now: DoingNow::default(),
            changed_lines,
            subagents,
            crew,
            crew_ended,
            stands: None,
            can: None,
            manages: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Map, Value, json};

    /// A row with every field set, each to a value that is said: so
    /// whatever `shared` clears shows. A wait's `words` are left out: `shared`
    /// clears them inside `waits`, which is the Task's, and a list reads a
    /// row with waits (`heardRow`).
    fn every_part() -> ListedThread {
        let id = "0196a4f2-6a3c-7000-8000-000000000001";
        serde_json::from_value(json!({
            "id": id, "harness": "fake", "title": "A Task", "updated_at": 9,
            "was": "Its name before", "copy": "its-copy", "kind": "arc", "main": true,
            "plan": [{ "text": "A step", "state": "pending" }],
            "plan_mode": true, "agent": id, "parent": id,
            "latest": { "turn": id, "state": "done", "began": 1 }, "starting": true,
            "asking": [{ "item": id, "title": "?" }],
            "message": "Hello",
            "waits": [{ "source": "github", "subject": "#1", "label": "PR #1", "since": 1 }],
            "later": { "at": 1, "by": { "kind": "agent", "id": id }, "until": 5 },
            "seen": id, "rung": "unread", "unread": 2, "hears": "every", "place": "18", "of": id,
            "archived": { "at": 3 }, "hidden": { "at": 4 }, "pinned": 6,
            "doing": { "what": "think", "since": 1 }, "stepped": 2, "compacting": true,
            "limit_until": 7, "shows": "doing",
            "changed_lines": { "added": 1, "removed": 2 },
            "subagents": { "working": 1, "failed": 0 },
            "crew": { "title": "A Crew", "phase": "Reads", "done": 1, "of": 2 },
            "crew_ended": { "title": "A Crew", "state": "done", "failed": 0 },
            "stands": { "stand": "turn" },
            "can": { "archive": true, "delete": true, "pin": true },
            "manages": true,
        }))
        .unwrap()
    }

    /// Writes `WHOSE` beside the generated types, as ts-rs writes them:
    /// each field of a row, the Task's or its reader's own, which `shared`
    /// leaves out, so a list that hears `thread.listed` keeps its reader's
    /// own (`withOwn`, P4-5). Its type names every field of the row, so a
    /// field `every_part` does not set fails the contract's typecheck. One
    /// source, the Rust (#4858).
    #[test]
    fn export_whose_each_part_of_a_row_is() {
        let row = every_part();
        let Value::Object(full) = serde_json::to_value(&row).unwrap() else {
            panic!("a row is an object")
        };
        let Value::Object(shared) = serde_json::to_value(row.shared()).unwrap() else {
            panic!("a row is an object")
        };
        let whose: Map<String, Value> = (full.iter())
            .map(|(key, value)| {
                let own = shared.get(key) != Some(value);
                (key.clone(), json!(if own { "reader" } else { "task" }))
            })
            .collect();
        assert_eq!(whose["seen"], "reader");
        assert_eq!(whose["title"], "task");
        let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") else {
            return;
        };
        let file = std::path::Path::new(&dir).join("agents/WHOSE.ts");
        let whose = serde_json::to_string(&whose).unwrap();
        let text = format!(
            "// Written by apps/agents/engine/src/model/listed.rs. Do not edit this file manually.\n\n\
             import type {{ ListedThread }} from \"./ListedThread\"\n\n\
             /** Whether each field of a Task's row is the Task's, the same for\n \
             * every reader, or its reader's own, which `thread.listed` leaves out\n \
             * (`ListedThread::shared`, P4-5). */\n\
             export const WHOSE = {whose} as const satisfies Record<\n  keyof ListedThread,\n  \"task\" | \"reader\"\n>\n"
        );
        if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text).unwrap();
        }
    }
}
