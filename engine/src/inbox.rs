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
//! What each Project's Tasks do, the pull requests they link and what its
//! terminals call for are what those Apps say of it in `agents.doing`,
//! `pulls.watch` and `terminal.calls`, heard as they hand it in
//! (`Handed`): the first two for the Projects whose list the Person read,
//! the third for each the engine lists for them, as none while they may
//! not run programs here.

use crate::calling::Heard;
use crate::status::Lists;
use banda_agents::HeardDoings;
use banda_calls::{Inbox, Reader};
use banda_kernel::{Event, EventFilter, Kernel, Participant, PersonId, ProjectId, Stream, now_ms};
use banda_pulls::HeardPulls;
use banda_terminal::HeardCalls;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};
use tokio::task::{AbortHandle, JoinSet};

/// How many pieces wait for a window that does not read them: one further
/// behind has its stream end, and reads it whole again.
const WAIT: usize = 64;

/// The App whose lists it says.
const AGENTS: &str = "agents";

/// The App whose terminals' calls it says, each Project's whole.
const TERMINAL: &str = "terminal";

/// The App whose pull requests it says, each Project's whole.
const PULLS: &str = "pulls";

/// Every App whose lists it says.
const SAYS: [&str; 3] = [AGENTS, TERMINAL, PULLS];

/// What the Apps hand in for each Project, as they are built.
#[derive(Clone)]
pub(crate) struct Handed {
    pub(crate) doings: HeardDoings,
    pub(crate) calls: HeardCalls,
    pub(crate) pulls: HeardPulls,
}

impl Handed {
    /// What `module` says of `project` as it changes, and what it says
    /// instead to one who may not run programs here, where it says only to one who may: what a
    /// terminal calls for is what a program printed (`terminal.calls`
    /// asks `Run`). None before its part is built.
    fn hear(&self, module: &str, project: ProjectId) -> Option<(Stream, Option<Value>)> {
        match module {
            AGENTS => Some((self.doings.hear(project)?, None)),
            PULLS => Some((self.pulls.hear(project)?, None)),
            TERMINAL => Some((
                self.calls.hear(project)?,
                Some(json!(banda_terminal::model::Calls {
                    terminals: Vec::new()
                })),
            )),
            _ => None,
        }
    }
}

/// Which Apps' lists the stream says, on each list and on `whole`: a
/// window takes the others' from their own Watches.
fn takes() -> Option<Vec<String>> {
    Some(SAYS.map(str::to_owned).to_vec())
}

/// A piece `module` says of a Project as a frame: what its Tasks do now,
/// where the agents part says it, else its list.
fn framed(project: ProjectId, module: &str, piece: Value) -> Inbox {
    match module {
        AGENTS => Inbox::Doing {
            project,
            module: module.to_owned(),
            piece,
        },
        _ => whole_list(project, module, piece),
    }
}

/// A Project's list of `module`'s, whole.
fn whole_list(project: ProjectId, module: &str, list: Value) -> Inbox {
    Inbox::Listed {
        project,
        module: module.to_owned(),
        list,
        takes: takes(),
    }
}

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
    let reader = Arc::new(reader);
    // As their role changes, the stream ends, and what it said is said
    // anew as the window opens it again.
    let mut roles = match kernel.machine() {
        Some(machine) => (kernel
            .follow(Participant::Person(reader.person), machine)
            .await)
            .ok()
            .map(|machine| machine.subscribe()),
        None => None,
    };
    let ran = reader.runs().await;
    let mut said: HashMap<ProjectId, Said> = HashMap::new();
    // What hears each App's stream of a Project: all end as this does.
    let mut hears: JoinSet<()> = JoinSet::new();
    let mut doing: HashMap<(ProjectId, &'static str), AbortHandle> = HashMap::new();
    // The Projects where the pulls part is off: each was said to have none,
    // so a window lets go of what it kept of one from before.
    let mut off: BTreeSet<ProjectId> = BTreeSet::new();
    let mut whole = false;
    loop {
        heard.catch_up(&mut lists).await;
        let listed: BTreeMap<ProjectId, Value> = (lists.lists())
            .filter_map(|(project, list)| Some((project, serde_json::to_value(list).ok()?)))
            .collect();
        let mut pieces = Vec::new();
        // A Project goes only as the engine lists it no more: one whose
        // Tasks were not read this time, as its App starts, keeps what was
        // said of it, so nothing shown blinks.
        let gone: BTreeSet<ProjectId> = (said.keys())
            .chain(doing.keys().map(|(project, _)| project))
            .filter(|project| !lists.listed().contains(project))
            .copied()
            .collect();
        if !gone.is_empty() {
            said.retain(|project, _| !gone.contains(project));
            off.retain(|project| !gone.contains(project));
            // What hears a Project that went has ended before it is said
            // gone, so nothing it heard comes after.
            let ended: Vec<_> = doing
                .extract_if(|(project, _), _| gone.contains(project))
                .map(|(_, hears)| hears)
                .collect();
            ended.iter().for_each(AbortHandle::abort);
            while ended.iter().any(|hears| !hears.is_finished()) {
                hears.join_next().await;
            }
            pieces.extend(gone.iter().map(|&project| Inbox::Gone { project }));
        }
        for (project, list) in listed {
            match said.get_mut(&project) {
                Some(was) => pieces.extend(was.moved(project, list)),
                None => {
                    said.insert(project, Said::of(&list));
                    pieces.push(whole_list(project, AGENTS, list));
                }
            }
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
                return;
            }
        }
        // What a Project's work does and its pull requests are said after
        // its list, which they go with, and heard again where they ended:
        // only a Project whose list this Person read, what they may read.
        // What its terminals call for is heard for each Project the engine
        // lists for them, as a window would ask `terminal.calls` of each,
        // its Tasks read or not.
        let says_of: Vec<(ProjectId, &'static str)> = (SAYS.into_iter())
            .flat_map(|module| {
                let projects: Vec<ProjectId> = match module {
                    TERMINAL => lists.listed().iter().copied().collect(),
                    _ => said.keys().copied().collect(),
                };
                projects.into_iter().map(move |project| (project, module))
            })
            .collect();
        for (project, module) in says_of {
            if doing
                .get(&(project, module))
                .is_some_and(|hears| !hears.is_finished())
            {
                continue;
            }
            if let Some((pieces, none)) = apps.hear(module, project) {
                if module == PULLS {
                    off.remove(&project);
                }
                let asks = none.map(|none| (reader.clone(), none));
                let one = hear(pieces, project, module, asks, says.clone());
                doing.insert((project, module), hears.spawn(one));
            } else if module == PULLS && off.insert(project) {
                let none = json!(banda_pulls::model::Listed::default());
                if (says.send(json!(whole_list(project, PULLS, none))).await).is_err() {
                    return;
                }
            }
        }
        let ms = now_ms();
        let moved = tokio::select! {
            moved = heard.moved() => Some(moved),
            () = lists.looks_next(ms) => None,
            // A stream an App said ended, as a Project's pull requests do
            // with it: one opened again under its ID is heard anew.
            Some(_) = hears.join_next() => None,
            () = says.closed() => return,
            // The stream ends, and what it said is said anew as the window
            // opens it again. Where it fell behind, only if their right
            // moved: what a terminal calls for asks it itself.
            behind = changes(&mut roles, reader.person) => {
                if !behind || reader.runs().await != ran {
                    return;
                }
                None
            }
        };
        if let Some(moved) = moved {
            heard.gather(moved, &mut lists).await;
        }
    }
}

/// Returns as a fact of `person`'s role on this machine comes, false, or
/// as what tells it falls behind, true: one it let go of may have been
/// theirs.
async fn changes(roles: &mut Option<broadcast::Receiver<Arc<Event>>>, person: PersonId) -> bool {
    let theirs = EventFilter {
        module: Some("members".to_owned()),
        subject: Some(person.to_string()),
        kinds: Some(vec!["changed".to_owned()]),
    };
    while let Some(facts) = roles {
        match facts.recv().await {
            Ok(fact) if theirs.matches(&fact) => return false,
            Ok(_) => {}
            Err(broadcast::error::RecvError::Lagged(_)) => return true,
            Err(broadcast::error::RecvError::Closed) => *roles = None,
        }
    }
    std::future::pending().await
}

/// Says each piece `module` says of `project`, as [`framed`] makes it one,
/// until it ends or `says` closes. Where it `asks` whether its reader may
/// run programs here, it says its none to one who may not, as it goes,
/// once while it stays none.
async fn hear(
    mut pieces: Stream,
    project: ProjectId,
    module: &'static str,
    asks: Option<(Arc<Reader>, Value)>,
    says: mpsc::Sender<serde_json::Value>,
) {
    let mut said_none = false;
    while let Some(mut piece) = pieces.recv().await {
        if let Some((reader, none)) = &asks {
            let may = reader.runs().await;
            if !may {
                if said_none {
                    continue;
                }
                piece = none.clone();
            }
            said_none = !may;
        }
        if says
            .send(json!(framed(project, module, piece)))
            .await
            .is_err()
        {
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
