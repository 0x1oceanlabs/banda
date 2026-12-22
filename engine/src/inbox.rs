//! What waits for a Person across this machine's Projects, said to a window
//! or a phone of theirs in one stream, `calls.inbox` (P4-5b, #4967).
//!
//! It is read as `calling.rs` reads what calls them: in the engine's own
//! process, as that Person and by their rights, `agents.tasks` of each
//! Project whose folder is there, read again as a fact moves it. So whose
//! marks a row carries is the agents module's one rule
//! (`starters::Reader`), and this has none of its own.
//!
//! A fact is only a cue to read again: no part of it leaves this process.
//! What the stream says is what that read answered, each row only where it
//! is not the whole row it said last, so another Person's mark, which the
//! kernel tells them alone, never shows in it, not even as a row said
//! again (#4967).
//!
//! What each Project's Tasks do and what its terminals call for are what
//! those Apps say of it in `agents.doing` and `terminal.calls`, heard as
//! they hand it in (`Handed`): the first for the Projects whose list the
//! Person read, the second for each the engine lists for them, while they
//! may run programs here.

use crate::calling::Heard;
use crate::status::Lists;
use banda_agents::HeardDoings;
use banda_calls::{Inbox, Reader};
use banda_kernel::{Event, Kernel, Participant, PersonId, ProjectId, Stream, now_ms};
use banda_terminal::HeardCalls;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};
use tokio::task::AbortHandle;

/// How many pieces wait for a window that does not read them: one further
/// behind has its stream end, and reads it whole again.
const WAIT: usize = 64;

/// The App whose lists it says.
const AGENTS: &str = "agents";

/// The App whose terminals' calls it says, each Project's whole.
const TERMINAL: &str = "terminal";

/// What the Apps hand in for each Project, as they are built.
#[derive(Clone)]
pub(crate) struct Handed {
    pub(crate) doings: HeardDoings,
    pub(crate) calls: HeardCalls,
}

impl Handed {
    /// What `module` says of `project` as it changes, each piece as a
    /// frame of the stream; none before its part is built.
    fn hear(&self, module: &'static str, project: ProjectId) -> Option<(Stream, Framed)> {
        match module {
            AGENTS => Some((self.doings.hear(project)?, |project, piece| Inbox::Doing {
                project,
                module: AGENTS.to_owned(),
                piece,
            })),
            TERMINAL => Some((self.calls.hear(project)?, |project, list| Inbox::Listed {
                project,
                module: TERMINAL.to_owned(),
                list,
                takes: takes(),
            })),
            _ => None,
        }
    }
}

/// Which Apps' lists the stream says, on each list and on `whole`: a
/// window takes the others' from their own Watches.
fn takes() -> Option<Vec<String>> {
    Some(vec![AGENTS.to_owned(), TERMINAL.to_owned()])
}

/// How a piece an App says of a Project becomes a frame.
type Framed = fn(ProjectId, Value) -> Inbox;

/// `reader`'s stream, which ends as they let go of it.
pub(crate) fn open(kernel: Arc<Kernel>, handed: Handed, reader: Reader) -> Stream {
    let (says, stream) = mpsc::channel(WAIT);
    tokio::spawn(follow(kernel, handed, reader, says));
    stream
}

/// Says what waits for `reader` on `says`, until it closes.
async fn follow(
    kernel: Arc<Kernel>,
    apps: Handed,
    reader: Reader,
    says: mpsc::Sender<serde_json::Value>,
) {
    let mut lists = Lists::open(kernel.machine());
    let mut heard = Heard::new(kernel.clone(), reader.person);
    // Heard before what they may is asked, so no change of their role
    // falls between. Where it cannot be heard now, a change of it could
    // not end the stream: it ends, and the window opens it again.
    let mut roles = match kernel.machine() {
        Some(machine) => match kernel
            .follow(Participant::Person(reader.person), machine)
            .await
        {
            Ok(machine) => Some(machine.subscribe()),
            Err(_) => return,
        },
        None => None,
    };
    // What a terminal calls for is what a program printed: heard for one
    // who may run programs here, as `terminal.calls` asks. One who may not
    // is told none, once for each Project. It is asked once their
    // lists were first read, long after a role a fact said before it heard
    // them became the kernel's.
    let mut asked = None;
    let none = serde_json::to_value(banda_terminal::model::Calls {
        terminals: Vec::new(),
    });
    let mut said: HashMap<ProjectId, Said> = HashMap::new();
    let mut nones = BTreeSet::new();
    let mut doing: HashMap<(ProjectId, &'static str), AbortHandle> = HashMap::new();
    let mut whole = false;
    loop {
        heard.catch_up(&mut lists).await;
        let runs = match asked {
            Some(runs) => runs,
            None => *asked.insert(reader.runs().await),
        };
        let listed: BTreeMap<ProjectId, Value> = (lists.lists())
            .filter_map(|(project, list)| Some((project, serde_json::to_value(list).ok()?)))
            .collect();
        let mut pieces = Vec::new();
        // A Project goes only as the engine lists it no more: one whose
        // Tasks were not read this time, as its App starts, keeps what was
        // said of it, so nothing shown blinks.
        let gone: BTreeSet<ProjectId> = (said.keys())
            .chain(doing.keys().map(|(project, _)| project))
            .chain(&nones)
            .filter(|project| !lists.listed().contains(project))
            .copied()
            .collect();
        pieces.extend(gone.iter().map(|&project| Inbox::Gone { project }));
        said.retain(|project, _| !gone.contains(project));
        nones.retain(|project| !gone.contains(project));
        doing.retain(|(project, _), hears| {
            let stays = !gone.contains(project);
            if !stays {
                hears.abort();
            }
            stays
        });
        for (project, list) in listed {
            match said.get_mut(&project) {
                Some(was) => pieces.extend(was.moved(project, list)),
                None => {
                    said.insert(project, Said::of(&list));
                    pieces.push(Inbox::Listed {
                        project,
                        module: AGENTS.to_owned(),
                        list,
                        takes: takes(),
                    });
                }
            }
        }
        // One who may not run programs is told no terminal calls them, of
        // each Project the engine lists for them, after its list where
        // there is one.
        if let (false, Ok(none)) = (runs, &none) {
            let told = lists
                .listed()
                .iter()
                .filter(|&&project| nones.insert(project));
            pieces.extend(told.map(|&project| Inbox::Listed {
                project,
                module: TERMINAL.to_owned(),
                list: none.clone(),
                takes: takes(),
            }));
        }
        if !whole && lists.whole() && lists.listed().iter().all(|it| said.contains_key(it)) {
            whole = true;
            let projects = said.keys().copied().collect();
            pieces.push(Inbox::Whole {
                projects,
                takes: takes(),
            });
        }
        for piece in pieces {
            if says.send(json!(piece)).await.is_err() {
                return stop(doing);
            }
        }
        // What a Project's work does is said after its list, which it goes
        // with, and heard again where it ended: only a Project whose list
        // this Person read, what they may read. What its terminals call for
        // is heard for each Project the engine lists for them, as a window
        // would ask `terminal.calls` of each, its Tasks read or not.
        let terminals = lists.listed().iter().filter(|_| runs);
        let hears: Vec<(ProjectId, &'static str)> = (said.keys().map(|&project| (project, AGENTS)))
            .chain(terminals.map(|&project| (project, TERMINAL)))
            .collect();
        for (project, module) in hears {
            if doing
                .get(&(project, module))
                .is_some_and(|hears| !hears.is_finished())
            {
                continue;
            }
            if let Some((pieces, framed)) = apps.hear(module, project) {
                let hears = hear(pieces, project, framed, says.clone());
                doing.insert((project, module), tokio::spawn(hears).abort_handle());
            }
        }
        let ms = now_ms();
        let moved = tokio::select! {
            moved = heard.moved() => Some(moved),
            () = lists.looks_next(ms) => None,
            () = says.closed() => return stop(doing),
            theirs = changes(&mut roles, reader.person) => {
                // The stream ends, and what they may is decided anew as
                // the window opens it again: their role is the kernel's
                // only once its fact was said, so a fact of theirs ends
                // it as it comes.
                if theirs || reader.runs().await != runs {
                    return stop(doing);
                }
                None
            }
        };
        if let Some(moved) = moved {
            heard.gather(moved, &mut lists).await;
        }
    }
}

/// Ends what tells what each Project's work does and its terminals call
/// for.
fn stop(doing: HashMap<(ProjectId, &'static str), AbortHandle>) {
    doing.into_values().for_each(|doing| doing.abort());
}

/// Returns as `person`'s role on this machine changed, or what tells it
/// ended, true, or may have: as it falls behind.
async fn changes(roles: &mut Option<broadcast::Receiver<Arc<Event>>>, person: PersonId) -> bool {
    let Some(facts) = roles else {
        return std::future::pending().await;
    };
    let person = person.to_string();
    loop {
        match facts.recv().await {
            Ok(fact)
                if fact.module == "members"
                    && fact.kind == "changed"
                    && fact.subject.as_deref() == Some(&person) =>
            {
                return true;
            }
            Ok(_) => {}
            Err(broadcast::error::RecvError::Lagged(_)) => return false,
            // As the machine's log opens anew: the window opens it again
            // on the log there is.
            Err(broadcast::error::RecvError::Closed) => return true,
        }
    }
}

/// Says each piece `project`'s App says, as `framed` makes it a frame,
/// until it ends or `says` closes.
async fn hear(
    mut pieces: Stream,
    project: ProjectId,
    framed: Framed,
    says: mpsc::Sender<serde_json::Value>,
) {
    while let Some(piece) = pieces.recv().await {
        if says.send(json!(framed(project, piece))).await.is_err() {
            return;
        }
    }
}

/// A Project's list as the stream said it last: each row whole by its ID,
/// and its other fields but where it stands in the log, which moves with
/// each read and says nothing of the list.
#[derive(Debug, Default, PartialEq)]
struct Said {
    rows: BTreeMap<String, Value>,
    head: Map<String, Value>,
}

impl Said {
    fn of(list: &Value) -> Said {
        let mut head = list.as_object().cloned().unwrap_or_default();
        head.remove("at");
        let rows = match head.remove("tasks") {
            Some(Value::Array(rows)) => rows,
            _ => Vec::new(),
        };
        let rows = (rows.into_iter())
            .filter_map(|row| Some((row.get("id")?.as_str()?.to_owned(), row)))
            .collect();
        Said { rows, head }
    }

    /// What changed in `project`'s list, now `list`, since it was said:
    /// each row and each other field compared whole. None where nothing
    /// did, and then it says nothing.
    fn moved(&mut self, project: ProjectId, list: Value) -> Option<Inbox> {
        let now = Said::of(&list);
        if now == *self {
            return None;
        }
        let rows = (now.rows.iter())
            .filter(|(id, row)| self.rows.get(*id) != Some(row))
            .map(|(_, row)| row.clone())
            .collect();
        let gone = (self.rows.keys())
            .filter(|id| !now.rows.contains_key(*id))
            .cloned()
            .collect();
        let mut head: Map<String, Value> = (now.head.iter())
            .filter(|(key, value)| self.head.get(*key) != Some(value))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        // A field gone is said as none.
        for key in self.head.keys().filter(|key| !now.head.contains_key(*key)) {
            head.insert(key.clone(), Value::Null);
        }
        // Where it stands goes with each change, never alone: what was sent
        // there settles as the list hears it (`sent.ts`).
        if let Some(at) = list.get("at") {
            head.insert("at".to_owned(), at.clone());
        }
        *self = now;
        Some(Inbox::Moved {
            project,
            module: AGENTS.to_owned(),
            rows,
            gone,
            head,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(at: i64, rows: Value, arcs: i64) -> Value {
        json!({ "at": at, "tasks": rows, "arcs": { "unread": arcs }, "rows": true })
    }

    #[test]
    fn a_list_read_again_says_only_what_changed_and_nothing_where_nothing_did() {
        let project = ProjectId::new();
        let first = list(
            10,
            json!([{ "id": "a", "title": "A" }, { "id": "b", "title": "B" }]),
            0,
        );
        let mut said = Said::of(&first);
        let again = list(
            12,
            json!([{ "id": "a", "title": "A" }, { "id": "b", "title": "B" }]),
            0,
        );
        assert_eq!(
            said.moved(project, again),
            None,
            "where it stands in the log is no change"
        );
        let moved = list(
            14,
            json!([{ "id": "b", "title": "B2" }, { "id": "c", "title": "C" }]),
            2,
        );
        let Some(Inbox::Moved {
            rows, gone, head, ..
        }) = said.moved(project, moved)
        else {
            panic!("it moved");
        };
        assert_eq!(
            rows,
            vec![
                json!({ "id": "b", "title": "B2" }),
                json!({ "id": "c", "title": "C" })
            ]
        );
        assert_eq!(gone, vec!["a".to_owned()]);
        assert_eq!(
            Value::Object(head),
            json!({ "arcs": { "unread": 2 }, "at": 14 })
        );
    }

    #[test]
    fn a_field_the_list_no_longer_says_is_said_as_none() {
        let project = ProjectId::new();
        let mut said = Said::of(&json!({ "at": 1, "tasks": [], "went": [{ "thread": "a" }] }));
        let Some(Inbox::Moved { head, .. }) = said.moved(project, json!({ "at": 2, "tasks": [] }))
        else {
            panic!("it moved");
        };
        assert_eq!(Value::Object(head), json!({ "went": null, "at": 2 }));
    }
}
