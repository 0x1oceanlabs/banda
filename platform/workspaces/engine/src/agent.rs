//! An Agent's panes: visibility behind a wall, opening in a Project or Copy,
//! moving and closing the Panes an Agent opened, and placing remote requests.

use crate::fact::{Changed, Fact};
use crate::model::{self, Arrangement, PaneId, Seed, Shown};
use crate::placing::Facts;
use crate::store::{Changing, Say, all, all_begun, anywhere, load};
use crate::{
    AgentPane, AskedBeside, Done, MoveOwn, MovePane, OnePane, OpenPane, Opened, PaneAsked,
    PlaceAsked, Placed, SeenColumn, SeenPane, SeenWorkspace, Workspaces, closed, commands,
    shows_only,
};
use banda_kernel::{AgentId, Call, Nothing, Reach, Refusal, Wall};
use rusqlite::OptionalExtension;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use uuid::Uuid;

/// An App's screen, the platform's own kind: the one an Agent opens
/// whatever Apps this engine has.
pub(crate) const SCREEN: AgentPane = AgentPane {
    opens: a_screen,
    ..AgentPane::shows("apps.view")
};

/// A Thread's Pane.
const THREAD: &str = "agents.task";

/// Refuses an App's screen an Agent opens without saying which: the App
/// and its view, by name. The screen reads; what its controls send, the
/// Person's click sends, as the Person.
fn a_screen(args: &Value) -> Result<(), Refusal> {
    shows_only(args, &["app", "view", "args"])?;
    let named = |arg: &str| args.get(arg).is_some_and(Value::is_string);
    let takes = args.get("args").is_none_or(Value::is_object);
    if named("app") && named("view") && takes {
        return Ok(());
    }
    Err(Refusal::invalid(
        "An App's screen is one of its views: args {\"app\": \"<id>\", \"view\": \"<name>\"}, \
         with \"args\": {…} when the view takes any.",
    ))
}

/// Holds the folder a Pane shows for an Agent, and the row it picks there,
/// inside the Project its pass is for, as the path guard reads them, links
/// and `..` followed (ADR 0073, decision 14): one outside is refused. The
/// folder is named whole, from the Project's, as the Pane takes it. The
/// args of a kind that shows no folder stay as they are.
async fn in_its_project(call: &Call, kind: &AgentPane, args: &mut Value) -> Result<(), Refusal> {
    let Some((folder, row)) = kind.folder else {
        return Ok(());
    };
    let asked = args[folder].as_str().unwrap_or_default();
    let dir = Reach::of_machine(call, asked).await?.into_path();
    if let Some(row) = args[row].as_str() {
        Reach::of_machine(call, dir.join(row)).await?;
    }
    args[folder] = dir.display().to_string().into();
    Ok(())
}

/// Names the Copy the caller's session works in, in the arg `copy` of a
/// Pane whose kind takes one (ADR 0145, decision 10): that Copy and no
/// other, as its pass names no other (the kernel's `seen`), or its shell
/// runs there (`Call::works_in`), whatever its Agent gave there. Args
/// that are no object become one.
fn in_its_copy(call: &Call, kind: &AgentPane, args: &mut Value) {
    let Some(copy) = call.works_in().filter(|_| kind.takes_copy) else {
        return;
    };
    if !args.is_object() {
        *args = Value::Object(serde_json::Map::new());
    }
    args["copy"] = copy.into();
}

/// Writes whole, from the folder the caller's session works in, its
/// Project's or a Copy's, the path a kind names its file by, where it is
/// relative (`AgentPane.file`; ADR 0145, decision 10): the window names
/// each file whole, and one file is one Pane. Joined, not held there, as
/// no Project holds such a path, and the disk is not asked of it: a `..`
/// is taken out only where it starts the path, as past a link it may lead
/// elsewhere. One from the root, and one whose folder is gone, stay as
/// given. Answers the path as given where a Pane may have it so, of the
/// Project's folder: one kept from before its paths were written whole,
/// or since its Task was of no Project.
async fn from_its_folder(call: &Call, kind: &AgentPane, args: &mut Value) -> Option<Value> {
    let arg = kind.file?;
    let path = args.get(arg)?.as_str()?;
    let asked = Path::new(path);
    if asked.has_root() || asked.is_absolute() {
        return None;
    }
    let mut whole = Reach::of_machine(call, ".").await.ok()?.into_path();
    let mut rest = asked.strip_prefix(".").unwrap_or(asked);
    while let Ok(past) = rest.strip_prefix("..") {
        whole.pop();
        rest = past;
    }
    whole.extend(rest);
    let given = std::mem::replace(&mut args[arg], whole.display().to_string().into());
    call.works_in().is_none().then_some(given)
}

/// The args an Agent gave a Pane, without the Copy the workspaces wrote
/// for a kind that takes one: what its kind's rule is asked again of, as
/// another machine's window places it.
fn as_given(kind: &AgentPane, args: &Value) -> Value {
    let mut given = args.clone();
    if kind.takes_copy
        && let Some(given) = given.as_object_mut()
    {
        given.remove("copy");
    }
    given
}

/// How much of a Pane a caller sees (ADR 0032).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sight {
    /// All of it: the owner, or an Agent of its Project.
    Whole,
    /// Where it is and what it is, not its args: an Agent of another
    /// Project whose Person lets it see the others.
    Outline,
    /// Nothing: behind the wall.
    Hidden,
}

/// How much of `pane` a caller behind `wall` sees.
pub(crate) fn sight(wall: Option<Wall>, pane: &model::Pane) -> Sight {
    match wall {
        None => Sight::Whole,
        Some(wall) if wall.project == pane.shows.project => Sight::Whole,
        Some(wall) if wall.sees_others => Sight::Outline,
        Some(_) => Sight::Hidden,
    }
}

/// The Pane `pane`, when a caller behind `wall` sees it; a Pane it does
/// not is as if the workspaces did not show it.
pub(crate) fn seen(list: &Arrangement, wall: Wall, pane: PaneId) -> Result<&model::Pane, Refusal> {
    model::panes(list)
        .find(|other| other.id == pane && sight(Some(wall), other) != Sight::Hidden)
        .ok_or_else(no_such_pane)
}

pub(crate) fn no_such_pane() -> Refusal {
    Refusal::not_found("The workspaces show no such Pane.")
}

/// Drops the words a Thread's Pane an Agent opened would send first,
/// whenever it was kept: they are the Person's alone to give (ADR 0083,
/// decision 3).
pub(crate) fn unasked(pane: &mut model::Pane) {
    if pane.by.is_some()
        && pane.shows.kind == THREAD
        && let Some(args) = pane.shows.args.as_object_mut()
    {
        args.remove("ask");
    }
}

/// A Pane an Agent opened, and what it opens by (`Workspaces::for_agent`).
pub(crate) struct ForAgent {
    pub(crate) shows: Shown,
    /// What this machine places by, read before the change.
    pub(crate) facts: Facts,
    /// Its kind opens as a Group of its own.
    pub(crate) grouped: bool,
    /// Its Project is of no Project.
    pub(crate) scratch: bool,
    /// The Thread its Agent's pass was made for.
    pub(crate) thread: Option<Uuid>,
    pub(crate) by: AgentId,
    /// The arg its kind names a file by (`AgentPane.file`).
    pub(crate) file: Option<&'static str>,
    /// The file's path as its Agent gave it (`from_its_folder`).
    pub(crate) given: Option<Value>,
    /// The Pane it asks to open beside.
    pub(crate) near: Option<PaneId>,
}

impl Workspaces {
    pub(crate) async fn panes(
        &self,
        call: Call,
        _: Nothing,
    ) -> Result<Vec<SeenWorkspace>, Refusal> {
        let wall = call.wall();
        let me = call.participant().agent();
        let whose = self.whose(&call);
        // Only an Agent's answer holds what other devices show.
        let read = move |sql: &rusqlite::Connection| match wall {
            Some(_) => all(sql, whose),
            None => Ok(vec![(whose, load(sql, whose)?)]),
        };
        let (_, all) = call.project().view(read).await?;
        let mut others = all.into_iter().map(|(_, list)| list);
        let list = others.next().unwrap_or_default();
        let seen = |pane: &model::Pane| {
            let sight = sight(wall, pane);
            (sight != Sight::Hidden).then(|| SeenPane {
                id: pane.id,
                project: pane.shows.project,
                kind: pane.shows.kind.clone(),
                args: (sight == Sight::Whole).then(|| self.args_seen(wall, &pane.shows)),
                yours: me.is_some() && pane.by == me,
            })
        };
        let mut shown: Vec<SeenWorkspace> = list
            .iter()
            .map(|workspace| SeenWorkspace {
                id: workspace.id,
                columns: (workspace.columns.iter())
                    .filter_map(|column| {
                        let panes: Vec<_> = column.panes.iter().filter_map(seen).collect();
                        (!panes.is_empty()).then_some(SeenColumn {
                            id: column.id,
                            panes,
                        })
                    })
                    .collect(),
            })
            .filter(|workspace| !workspace.columns.is_empty())
            .collect();
        // An Agent's Project's Panes that only another device's
        // arrangement has, each once, in the first that has it: what its
        // tools reach, they list.
        let Some(wall) = wall else {
            return Ok(shown);
        };
        let mut listed: BTreeSet<PaneId> = model::panes(&list).map(|pane| pane.id).collect();
        for list in others {
            for (workspace, column) in
                (list.iter()).flat_map(|w| w.columns.iter().map(move |c| (w, c)))
            {
                let theirs = |pane: &&model::Pane| pane.shows.project == wall.project;
                for pane in column.panes.iter().filter(theirs) {
                    if !listed.insert(pane.id) {
                        continue;
                    }
                    let Some(pane) = seen(pane) else { continue };
                    let at = (shown.iter()).position(|seen| seen.id == workspace.id);
                    let at = at.unwrap_or_else(|| {
                        shown.push(SeenWorkspace {
                            id: workspace.id,
                            columns: Vec::new(),
                        });
                        shown.len() - 1
                    });
                    let columns = &mut shown[at].columns;
                    match columns.iter_mut().find(|seen| seen.id == column.id) {
                        Some(column) => column.panes.push(pane),
                        None => columns.push(SeenColumn {
                            id: column.id,
                            panes: vec![pane],
                        }),
                    }
                }
            }
        }
        Ok(shown)
    }

    pub(crate) async fn open_pane(&self, call: Call, open: OpenPane) -> Result<Opened, Refusal> {
        let (wall, me) = walled(&call)?;
        let mut args = open.args;
        let kind = self.an_agents(&open.kind, &args)?;
        in_its_project(&call, kind, &mut args).await?;
        in_its_copy(&call, kind, &mut args);
        let shows = Shown {
            project: wall.project,
            kind: open.kind,
            args,
        };
        let thread = call.thread();
        let mut opening = (self.for_agent(&call, shows, thread, me, None)).await;
        // Of no Project, the folder moves as the Person makes it one: a
        // relative path is read from wherever it is then.
        if call.works_in().is_some() || !opening.scratch {
            opening.given = from_its_folder(&call, kind, &mut opening.shows.args).await;
        }
        // Said in the machine's log, for the windows of other machines
        // that show the Agent's Thread: each places it in its own
        // arrangement (ADR 0120, decision 6). A pass that names no Thread
        // has no Group there to go into.
        let shows = &opening.shows;
        let said = thread.map(|thread| PaneAsked {
            thread,
            project: shows.project,
            kind: shows.kind.clone(),
            args: shows.args.clone(),
            beside: (open.beside.as_ref()).map(|beside| AskedBeside {
                pane: beside.pane,
                side: beside.side,
            }),
        });
        let author = call.participant();
        let beside = open.beside;
        opening.near = beside.as_ref().map(|beside| beside.pane);
        let cards = self.cards.devices();
        let changing = Changing::of(&call, Fact::Opened, None, Say::Whole)?;
        let whose = self.whose(&call);
        let (pane, new) = call
            .command(move |tx| {
                let all = all_begun(tx, whose)?;
                // A Pane to open beside is one some arrangement shows;
                // where it is not, the Pane goes where the Flow says.
                if let Some(beside) = &beside {
                    anywhere(&all, wall, beside.pane)?;
                }
                // Beside the caller's own, each arrangement that shows the
                // Agent's Thread (ADR 0101, call 2), as `place_asked`
                // holds it for another machine's Agent.
                let mut all: Vec<_> = (all.into_iter().enumerate())
                    .filter(|(at, (_, list))| *at == 0 || opening.group(list).is_some())
                    .map(|(_, one)| one)
                    .collect();
                // Those that show it come first: where the caller's own
                // does not, it is told the Pane in its own Group.
                all.sort_by_key(|(_, list)| opening.group(list).is_none());
                if let Some(said) = said {
                    let thread = said.thread.to_string();
                    tx.say(&Fact::PaneAsked(said), Some(&thread), author)?;
                }
                // One shown already in an arrangement keeps its ID in each
                // it is new in: the first's.
                let known = all.iter().find_map(|(_, list)| opening.known(list));
                let id = known.map(|pane| pane.id);
                let mut opened = changing.each(tx, &all, |device, list, seed| {
                    let place = beside
                        .and_then(|beside| beside.place(list, wall).ok())
                        .map(|place| opening.beside(list, place, cards.contains(&device)));
                    opening.open(list, place, id, seed)
                })?;
                // The first answers: another that refuses keeps its own
                // as it was.
                Ok(opened.swap_remove(0)?)
            })
            .await?;
        Ok(Opened { pane, new })
    }

    pub(crate) async fn place_asked(
        &self,
        call: Call,
        asked: PlaceAsked,
    ) -> Result<Placed, Refusal> {
        // Checked as an Agent's, though the window asks: what the other
        // machine's log says is no more than its Agent could ask here,
        // but for the Copy that machine's workspaces wrote.
        let kind = (self.agents().find(|pane| pane.kind == asked.kind)).copied();
        match kind {
            Some(kind) => self.an_agents(&asked.kind, &as_given(&kind, &asked.args))?,
            None => self.an_agents(&asked.kind, &asked.args)?,
        };
        if !self.elsewhere.contains(&asked.kind) {
            return Err(Refusal::invalid(format!(
                "This Banda does not show {} for another machine's Project yet.",
                asked.kind
            )));
        }
        let PlaceAsked {
            from,
            at,
            by,
            thread,
            project,
            kind,
            args,
            scratch,
        } = asked;
        let shows = Shown {
            project,
            kind,
            args,
        };
        let opening = (self.for_agent(&call, shows, Some(thread), by, scratch)).await;
        let row = self.whose(&call).row();
        let (pane, new) = self
            .change(
                &call,
                Fact::Opened,
                None,
                Say::Whole,
                move |list, tx, seed| {
                    let machine = from.to_string();
                    let kept: Option<i64> = (tx.sql())
                        .query_row(
                            "SELECT at FROM workspaces_placed WHERE device = ?1 AND machine = ?2",
                            [&row, &machine],
                            |row| row.get(0),
                        )
                        .optional()?;
                    // Placed through already: a reload or a second window places
                    // nothing twice.
                    if kept.is_some_and(|kept| at <= kept) {
                        return Ok((None, false));
                    }
                    tx.sql().execute(
                        "INSERT INTO workspaces_placed (device, machine, at) VALUES (?1, ?2, ?3)
                     ON CONFLICT (device, machine) DO UPDATE SET at = excluded.at",
                        rusqlite::params![row, machine, at],
                    )?;
                    // A Thread not shown here places nothing (ADR 0101, call 2).
                    if opening.group(list).is_none() {
                        return Ok((None, false));
                    }
                    let (pane, new) = opening.open(list, None, None, seed)?;
                    Ok((Some(pane), new))
                },
            )
            .await?;
        Ok(Placed { pane, new })
    }

    /// What a Pane an Agent opened, here or on another machine, opens by:
    /// read before the change, as it cannot wait.
    async fn for_agent(
        &self,
        call: &Call,
        shows: Shown,
        thread: Option<Uuid>,
        by: AgentId,
        scratch: Option<bool>,
    ) -> ForAgent {
        // Of its own machine's Projects the engine says it itself, and
        // takes the window's word only of another's.
        let known = self.scratch(call, shows.project).await;
        let kind = self.agents().find(|pane| pane.kind == shows.kind);
        ForAgent {
            facts: self.facts(),
            file: kind.and_then(|kind| kind.file),
            given: None,
            near: None,
            grouped: self.grouped.contains(&shows.kind),
            scratch: known.or(scratch) == Some(true),
            shows,
            thread,
            by,
        }
    }

    pub(crate) async fn move_own(&self, call: Call, moving: MoveOwn) -> Result<Done, Refusal> {
        let MoveOwn { pane, beside } = moving;
        let wall = walled(&call)?.0;
        let facts = self.facts();
        self.its_own(&call, Fact::Moved, pane, move |list, seed| {
            let moving = MovePane {
                pane,
                place: beside.place(list, wall)?,
                grouped: None,
            };
            commands::move_pane(list, moving, &facts, seed)
        })
        .await
    }

    pub(crate) async fn close_own(&self, call: Call, one: OnePane) -> Result<Done, Refusal> {
        let pane = one.pane;
        let facts = self.facts();
        self.its_own(&call, Fact::Closed, pane, move |list, seed| {
            closed::close(list, pane, &facts, seed)
        })
        .await
    }

    /// Runs an Agent's change of a Pane it opened in every arrangement
    /// that has it as its own. Done where any took it; where none did,
    /// refused as the first arrangement that shows the Pane refuses it,
    /// the caller's own with none.
    async fn its_own(
        &self,
        call: &Call,
        kind: fn(Changed) -> Fact,
        pane: PaneId,
        mut how: impl FnMut(&mut Arrangement, &Seed) -> Result<(), Refusal> + Send + 'static,
    ) -> Result<Done, Refusal> {
        let (wall, me) = walled(call)?;
        let changing = Changing::of(call, kind, Some(pane.to_string()), Say::Whole)?;
        let whose = self.whose(call);
        call.command(move |tx| {
            let all = all_begun(tx, whose)?;
            let shown = anywhere(&all, wall, pane).unwrap_or(0);
            let mut did = changing.each(tx, &all, |_, list, seed| {
                own(list, wall, me, pane)?;
                how(list, seed)
            })?;
            if did.iter().any(Result::is_ok) {
                return Ok(Done {});
            }
            Ok(did.swap_remove(shown).map(|()| Done {})?)
        })
        .await
    }
}

/// The wall and the Agent of a call to an Agent's tool.
fn walled(call: &Call) -> Result<(Wall, AgentId), Refusal> {
    match (call.wall(), call.participant().agent()) {
        (Some(wall), Some(agent)) => Ok((wall, agent)),
        _ => Err(Refusal::invalid(
            "This is an Agent's tool: a Person arranges with open, move_pane and close.",
        )),
    }
}

/// Refuses a Pane `agent` did not open.
fn own(list: &Arrangement, wall: Wall, agent: AgentId, pane: PaneId) -> Result<(), Refusal> {
    if seen(list, wall, pane)?.by == Some(agent) {
        Ok(())
    } else {
        Err(Refusal::forbidden(
            "An Agent moves and closes only the Panes it opened; ask your Person for the rest.",
        ))
    }
}
