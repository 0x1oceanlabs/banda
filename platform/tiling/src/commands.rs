//! The arrangement's commands, as functions of it with no store, and what
//! a client runs to draw ahead of the engine (ADR 0088, decision 11).
//! `apply` calls the model functions the module's handlers call, as they
//! call them; `open` is the handler's own. `tests/traces.rs` records what
//! `apply` does as golden traces. Compiled to WebAssembly
//! (`platform/tiling/wasm`), `apply` is what the window calls
//! (`client/web/src/tiling/engine.ts`), and it replays the traces through
//! the file it loads.
//!
//! What needs the module's store stays in the module: that it takes a
//! window's arrangement once, the workspaces set aside, the last Arrange
//! by Project that Undo puts back, the Agents' tools behind their walls,
//! the arrangement's upgrades as it is read, and the events. So does what
//! it knows of the kinds of Pane that open grouped: its handler of `open`
//! fills `grouped` from the kind when it is left out, and that of
//! `arrange` its `leads` from those kinds; `apply` takes both as sent. A
//! window sends them by the kinds that open grouped (`PaneKind.grouped`).
//!
//! Where a Pane with no place goes, and which move the row refuses, is
//! `placing`'s to say, by the `Facts` its caller knows: the engine its
//! own, a client what it believes the engine's are (ADR 0110,
//! decisions 5, 8 and 9). So a move runs here, behind that rule, for the
//! window, an Agent and `banda` alike.

use crate::closed;
use crate::columns::Display;
use crate::model::{
    self, Arrangement, ColumnId, GroupId, Named, Opening, PaneId, Place, Seed, Shown, Toward,
    WorkspaceId,
};
use crate::placing::{self, Asked, By, Facts, Moved, Refused, Via};
use banda_base::{ProjectId, Refusal};
use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use ts_rs::TS;

/// The commands `apply` runs: the module's own, but for those that need
/// its store (`set_aside`, `bring_back`, `unarrange`) and the Agents'
/// tools.
pub const METHODS: &[&str] = &[
    "open",
    "close",
    "reopen",
    "update",
    "name_pane",
    "move_pane",
    "move_column",
    "move_workspace",
    "size",
    "height",
    "tile_height",
    "even",
    "maximize",
    "display",
    "group",
    "regroup",
    "move_group",
    "fill",
    "tidy",
    "arrange",
    "take",
    "follow",
];

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Open {
    #[serde(flatten)]
    #[ts(flatten)]
    pub shows: Shown,
    /// Where the Person named one: a drop, "Open beside", a Pane that says
    /// where. Left out, where the Flow says (ADR 0110, decision 3).
    #[serde(default)]
    #[ts(optional)]
    pub place: Option<Place>,
    /// The Pane it is opened from, the one in front, which the Flow places
    /// it by. Left out, as from none.
    #[serde(default)]
    #[ts(optional)]
    pub from: Option<PaneId>,
    /// The workspace on its caller's screen, which the Flow places it by
    /// when no Pane is in front there. Left out, as on none.
    #[serde(default)]
    #[ts(optional)]
    pub on: Option<WorkspaceId>,
    /// It is an Agent's, opened for one as the tab a browser opens for it,
    /// so the Flow places it as what an Agent opens (ADR 0102, decision 4).
    #[serde(default)]
    #[ts(optional)]
    pub agents: Option<bool>,
    /// Its Project is of no Project: a scratch one, or a draft's, the
    /// machine's own ID (ADR 0046). Of its own machine's Projects the
    /// engine says it itself and takes no one's word; the window says it of
    /// another machine's (ADR 0110, decision 6). Left out, a Project's.
    #[serde(default)]
    #[ts(optional)]
    pub scratch: Option<bool>,
    /// The Pane it shows in place of, which leaves.
    #[serde(default)]
    #[ts(optional)]
    pub instead: Option<PaneId>,
    /// With `instead`: it shows what that Pane showed, in another Project,
    /// as a draft the Person moved there. In the row, on a workspace of
    /// another Project, it opens where the Flow says, from that Pane,
    /// which leaves all the same (ADR 0102, decision 3).
    #[serde(default)]
    #[ts(optional)]
    pub moved: Option<bool>,
    /// With a `place`: the Person brings it there, as a Pane moved, by
    /// "Open beside". In the row it never goes onto another Project's
    /// workspace, as no move does (ADR 0102, decision 6). Left out, it
    /// opens at the place named, whoever owns the workspace.
    #[serde(default)]
    #[ts(optional)]
    pub brought: Option<bool>,
    /// A new column's width; left out, as the rule of its kind says in
    /// `tiling.toml`, else the look's.
    #[serde(default)]
    #[ts(optional)]
    pub width: Option<String>,
    /// A new Pane even when one shows the same: a New Thread, a New Pane,
    /// as a browser's new window.
    #[serde(default)]
    #[ts(optional)]
    pub again: Option<bool>,
    /// A new Pane's column is in a Group from the start: the one the place
    /// puts it in, else a Group of its own, as a Thread opens, so what its
    /// Agent opens joins a Group already there (ADR 0065, decision 7).
    /// Left out, as its kind declares.
    #[serde(default)]
    #[ts(optional)]
    pub grouped: Option<bool>,
    /// How the Person asked for it, with no place: a click in `from`
    /// opens into its Thread's Group, a key beside it (ADR 0134). Left
    /// out, a key's.
    #[serde(default)]
    #[ts(optional)]
    pub via: Option<Via>,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct OnePane {
    /// The Pane's ID, as `panes` lists it.
    pub pane: PaneId,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct OneGroup {
    /// The Group's ID, as its columns name it.
    pub group: GroupId,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Update {
    pub pane: PaneId,
    #[schemars(with = "serde_json::Map<String, Value>")]
    pub args: Value,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct NamePane {
    pub pane: PaneId,
    /// What the Pane said it shows now; none, it said none.
    pub named: Option<Named>,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct MovePane {
    pub pane: PaneId,
    pub place: Place,
    /// Beside a Pane at a Group's end, a column of its own lands inside
    /// that Pane's Group (`true`) or outside it (`false`), as the mouse
    /// let it go (ADR 0065, decision 5). Left out, as the place says.
    #[serde(default)]
    #[ts(optional)]
    pub grouped: Option<bool>,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct MoveColumn {
    pub column: ColumnId,
    pub workspace: WorkspaceId,
    /// From the left, counted as if it had left its place; past the last,
    /// the last.
    pub index: usize,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct MoveWorkspace {
    pub workspace: WorkspaceId,
    /// From the top, counted as if it had left its place; past the last,
    /// the last above the empty one.
    pub index: usize,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Size {
    pub column: ColumnId,
    /// A share of the screen, such as `"1/2"`; left out, the look's.
    #[serde(default)]
    #[ts(optional)]
    pub width: Option<String>,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Height {
    pub pane: PaneId,
    /// A share of its column's height, such as `"1/3"`; left out, even.
    #[serde(default)]
    #[ts(optional)]
    pub height: Option<String>,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct TileHeight {
    pub column: ColumnId,
    /// A share of its Group's side panel's height, such as `"1/3"`; left
    /// out, half.
    #[serde(default)]
    #[ts(optional)]
    pub height: Option<String>,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct OneColumn {
    pub column: ColumnId,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Maximize {
    pub column: ColumnId,
    pub full: bool,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct ShowAs {
    pub column: ColumnId,
    /// Left out, as the look says.
    #[serde(default)]
    #[ts(optional)]
    pub display: Option<Display>,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Regroup {
    pub column: ColumnId,
    pub toward: Toward,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Fill {
    pub column: ColumnId,
    pub fill: bool,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Tidy {
    /// The workspace the Person looks at, which stays even empty.
    #[serde(default)]
    #[ts(optional)]
    pub keep: Option<WorkspaceId>,
    /// The Projects whose workspace stays even empty, as they have Threads
    /// (ADR 0102, decision 2). Left out, none.
    #[serde(default)]
    #[ts(as = "Option<Vec<ProjectId>>", optional)]
    pub projects: Vec<ProjectId>,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Arrange {
    /// The Projects that have a workspace of their own; any other's Panes,
    /// as one of no Project's (ADR 0046), go to a free one.
    #[serde(default)]
    #[ts(as = "Option<Vec<ProjectId>>", optional)]
    pub projects: Vec<ProjectId>,
    /// Only this Project's Panes move, as a Thread of no Project made a
    /// Project's does (ADR 0102, decision 7). Left out, every Project's.
    #[serde(default)]
    #[ts(optional)]
    pub only: Option<ProjectId>,
    /// The kinds of Pane that lead a Group, as an Agent's Thread does: the
    /// Group is its lead's Project's, and one with none is the Person's
    /// own (ADR 0102, decisions 4 and 6). Left out, those that open as a
    /// Group of their own.
    #[serde(default)]
    #[ts(optional)]
    pub leads: Option<Vec<String>>,
}

/// A Thread moved to another Project, and the Panes beside it follow
/// (ADR 0150, decisions 6 to 8).
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Follow {
    /// The Thread, as its Pane's args name it.
    pub thread: String,
    /// The Project it left.
    pub from: ProjectId,
    /// The Project it moved to, on any machine.
    pub to: ProjectId,
    /// What its own Pane shows there, as that Project lists it. Left
    /// out, the args it has.
    #[serde(default)]
    #[ts(optional)]
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub args: Option<Value>,
    /// What each Pane beside it shows there, as its App says for its
    /// kind. One left out stays as it is.
    #[serde(default)]
    #[ts(as = "Option<Vec<Followed>>", optional)]
    pub panes: Vec<Followed>,
    /// The Projects that have a workspace of their own, as `arrange`
    /// takes them: the Group goes to `to`'s in the row, and to a free
    /// one when `to` is not among them.
    #[serde(default)]
    #[ts(as = "Option<Vec<ProjectId>>", optional)]
    pub projects: Vec<ProjectId>,
    /// The kinds of Pane that lead a Group, as `arrange` takes them.
    #[serde(default)]
    #[ts(optional)]
    pub leads: Option<Vec<String>>,
}

/// A Pane beside a Thread that moved: what it shows where the Thread is
/// now.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Followed {
    pub pane: PaneId,
    /// Its args there. Left out, with `close`, it closes.
    #[serde(default)]
    #[ts(optional)]
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub args: Option<Value>,
    /// It closes: what it showed is the other Project's alone.
    #[serde(default)]
    #[ts(optional)]
    pub close: Option<bool>,
}

/// Puts a moved Thread's Group again on the Project it moved to, as
/// `workspaces.follow` says: by the row's rule in the row, and where it
/// stands in any other Flow. Whether a Pane showed the Thread.
pub fn follow(
    list: &mut Arrangement,
    follow: Follow,
    facts: &Facts,
    seed: &Seed,
) -> Result<bool, Refusal> {
    let Follow {
        thread,
        from,
        to,
        args,
        panes,
        projects,
        leads,
    } = follow;
    let leads = leads.unwrap_or_else(|| facts.leads.iter().cloned().collect());
    let panes = (panes.into_iter())
        .filter_map(|one| match (one.args, one.close) {
            (Some(args), _) => Some((one.pane, model::Again::Shows(args))),
            (None, Some(true)) => Some((one.pane, model::Again::Closes)),
            (None, _) => None,
        })
        .collect();
    let home = (facts.flow == placing::Flow::Row).then_some(projects.as_slice());
    model::follow(
        list,
        &leads,
        &Value::String(thread),
        (from, to),
        args,
        panes,
        home,
        seed,
    )
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Take {
    pub workspaces: Arrangement,
}

/// Opens a Pane as `workspaces.open` says; answers it, and whether it is
/// new. One the workspaces show already is only named, and keeps the Group
/// it is in or not. One with no place goes where `placing` says, by
/// `facts`, and one brought to a place is refused as a move there is. A
/// new column with no width takes the one its kind's rule gives.
pub fn open(
    list: &mut Arrangement,
    open: Open,
    facts: &Facts,
    seed: &Seed,
) -> Result<(PaneId, bool), Refusal> {
    let (again, new) = open.fresh(list);
    if let Some(place) = open.brought(new) {
        admit(list, facts, Moved::Brought(open.shows.project), place)?;
    }
    let Open {
        shows,
        mut place,
        from,
        on,
        agents,
        scratch,
        mut instead,
        moved,
        width,
        grouped,
        via,
        ..
    } = open;
    let grouped = grouped == Some(true);
    let project = shows.project;
    // The Pane it was moved from to another Project, when it opens
    // elsewhere: from there, and that Pane leaves once the new one stands.
    let away = (instead.filter(|_| place.is_none() && moved == Some(true)))
        .filter(|&other| placing::moves_away(list, facts.flow, project, other));
    if away.is_some() {
        instead = None;
    }
    if place.is_none() && instead.is_none() {
        let asked = Asked {
            flow: facts.flow,
            project,
            grouped,
            home: facts.at_home(&shows.kind),
            opens: facts.opens(&shows.kind),
            when: facts.when(&shows.kind),
            scratch: scratch == Some(true),
            from: away.or(from),
            on,
            by: match agents {
                Some(true) => By::Agent { thread: None },
                _ => By::Person {
                    via: via.unwrap_or_default(),
                },
            },
        };
        place = placing::place(list, &facts.leads, asked);
    }
    let replaces = instead.is_some();
    let opening = Opening {
        width: width.or_else(|| facts.width(&shows.kind)),
        shown: shows,
        place,
        instead,
        again,
        by: None,
        id: None,
    };
    let pane = model::open(list, opening, seed)?;
    if new && grouped {
        model::group_pane(list, pane, seed)?;
    } else if replaces {
        // In a Group's one Pane's place, and no Group's by its kind: loose,
        // as it would have opened beside (ADR 0134, decision 2).
        model::loosen_alone(list, pane)?;
    }
    if let Some(other) = away {
        model::close(list, other, seed)?;
    }
    Ok((pane, new))
}

/// The refusal the row gives the command `method`, by `facts`, with what
/// it is of: for a Pane, a column or a Group moved, and a Pane brought to
/// a place. None for a command the row lets go, for one that moves nothing
/// between workspaces, and for one whose params do not fit, which `apply`
/// refuses in its own words. A client asks it to word the engine's refusal
/// by the names it knows (ADR 0110, decision 8).
pub fn refused(list: &Arrangement, method: &str, params: Value, facts: &Facts) -> Option<Refused> {
    let (moving, place) = match method {
        "move_pane" => banda_base::decode::<MovePane>(params).ok()?.moved(),
        "move_column" => banda_base::decode::<MoveColumn>(params).ok()?.moved(false),
        "move_group" => banda_base::decode::<MoveColumn>(params).ok()?.moved(true),
        "open" => {
            let open: Open = banda_base::decode(params).ok()?;
            let (_, new) = open.fresh(list);
            (
                Moved::Brought(open.shows.project),
                open.brought(new)?.clone(),
            )
        }
        _ => return None,
    };
    placing::refuses(list, facts, moving, &place)
}

impl Open {
    /// Whether it opens a Pane `again`, though the workspaces show one of
    /// the same; and whether its Pane is new then.
    fn fresh(&self, list: &Arrangement) -> (bool, bool) {
        let again = self.again == Some(true) || self.instead.is_some();
        (again, again || model::showing(list, &self.shows).is_none())
    }

    /// The place it brings a `new` Pane to, which the row refuses as a
    /// move there.
    fn brought(&self, new: bool) -> Option<&Place> {
        (self.place.as_ref()).filter(|_| new && self.brought == Some(true))
    }
}

impl MovePane {
    /// What it moves, as the row asks whose it is, and where to.
    fn moved(&self) -> (Moved, Place) {
        (Moved::Pane(self.pane), self.place.clone())
    }
}

impl MoveColumn {
    /// What it moves, the column alone or with its `whole` Group, as the
    /// row asks whose it is, and where to.
    fn moved(&self, whole: bool) -> (Moved, Place) {
        let place = Place::Column {
            workspace: self.workspace,
            index: self.index,
        };
        let moving = if whole {
            Moved::Group(self.column)
        } else {
            Moved::Column(self.column)
        };
        (moving, place)
    }
}

/// Refuses a move the row refuses (`placing::refuses`).
fn admit(list: &Arrangement, facts: &Facts, moving: Moved, place: &Place) -> Result<(), Refusal> {
    placing::refuses(list, facts, moving, place).map_or(Ok(()), |refused| Err(refused.into()))
}

/// Moves a Pane as `workspaces.move_pane` says, unless the row refuses it.
pub fn move_pane(
    list: &mut Arrangement,
    moving: MovePane,
    facts: &Facts,
    seed: &Seed,
) -> Result<(), Refusal> {
    let (moved, place) = moving.moved();
    admit(list, facts, moved, &place)?;
    model::move_pane(list, moving.pane, &place, moving.grouped, seed)
}

/// Moves a column as `workspaces.move_column` says, or with `whole` the
/// Group it is in, as `workspaces.move_group`, unless the row refuses it.
pub fn move_column(
    list: &mut Arrangement,
    moving: MoveColumn,
    whole: bool,
    facts: &Facts,
    seed: &Seed,
) -> Result<(), Refusal> {
    let (moved, place) = moving.moved(whole);
    admit(list, facts, moved, &place)?;
    let MoveColumn {
        column,
        workspace,
        index,
    } = moving;
    if whole {
        model::move_group(list, column, workspace, index, seed)
    } else {
        model::move_column(list, column, workspace, index, seed)
    }
}

/// Runs the command `method`, one of `METHODS`, with its params, as the
/// module runs it by `facts`, and answers as it does: `{"pane", "new"}` for
/// `open` and `reopen`, `{}` for the rest. A refused command may leave `list` half changed, as the
/// model's functions do: keep it only when the command passes.
pub fn apply(
    list: &mut Arrangement,
    method: &str,
    params: Value,
    facts: &Facts,
    seed: &Seed,
) -> Result<Value, Refusal> {
    match method {
        "open" => {
            let opening: Open = read(list, seed, params)?;
            let (pane, new) = open(list, opening, facts, seed)?;
            return Ok(json!({ "pane": pane, "new": new }));
        }
        "close" => {
            let OnePane { pane } = read(list, seed, params)?;
            closed::close(list, pane, facts, seed)?;
        }
        "reopen" => {
            let OneGroup { group } = read(list, seed, params)?;
            let (pane, new) = closed::reopen(list, group, facts, seed)?;
            return Ok(json!({ "pane": pane, "new": new }));
        }
        "update" => {
            let Update { pane, args } = read(list, seed, params)?;
            model::update(list, pane, args)?;
        }
        "name_pane" => {
            let NamePane { pane, named } = read(list, seed, params)?;
            model::name(list, pane, named)?;
        }
        "move_pane" => {
            let moving = read(list, seed, params)?;
            move_pane(list, moving, facts, seed)?;
        }
        "move_column" => {
            let moving = read(list, seed, params)?;
            move_column(list, moving, false, facts, seed)?;
        }
        "move_workspace" => {
            let MoveWorkspace { workspace, index } = read(list, seed, params)?;
            model::move_workspace(list, workspace, index)?;
        }
        "size" => {
            let Size { column, width } = read(list, seed, params)?;
            model::size(list, column, width)?;
        }
        "height" => {
            let Height { pane, height } = read(list, seed, params)?;
            model::height(list, pane, height)?;
        }
        "tile_height" => {
            let TileHeight { column, height } = read(list, seed, params)?;
            model::tile_height(list, column, height)?;
        }
        "even" => {
            let OneColumn { column } = read(list, seed, params)?;
            model::even(list, column)?;
        }
        "maximize" => {
            let Maximize { column, full } = read(list, seed, params)?;
            model::maximize(list, column, full)?;
        }
        "display" => {
            let ShowAs { column, display } = read(list, seed, params)?;
            model::display(list, column, display)?;
        }
        "group" => {
            let OneColumn { column } = read(list, seed, params)?;
            model::group(list, column, seed)?;
        }
        "regroup" => {
            let Regroup { column, toward } = read(list, seed, params)?;
            model::regroup(list, column, toward)?;
        }
        "move_group" => {
            let moving = read(list, seed, params)?;
            move_column(list, moving, true, facts, seed)?;
        }
        "fill" => {
            let Fill { column, fill } = read(list, seed, params)?;
            model::fill(list, column, fill)?;
        }
        "tidy" => {
            let Tidy { keep, projects } = read(list, seed, params)?;
            model::tidy(list, keep, &projects);
        }
        "arrange" => {
            let Arrange {
                projects,
                only,
                leads,
            } = read(list, seed, params)?;
            model::arrange(list, &projects, only, &leads.unwrap_or_default(), seed);
        }
        "take" => {
            let Take { workspaces } = read(list, seed, params)?;
            model::take(list, workspaces, &facts.leads, seed)?;
        }
        "follow" => {
            let following = read(list, seed, params)?;
            follow(list, following, facts, seed)?;
        }
        other => {
            return Err(Refusal::invalid(format!(
                "The arrangement takes no command \"{other}\"."
            )));
        }
    }
    Ok(json!({}))
}

/// A command's params, read as the module reads them: first, then whether
/// the command ran before (`Seed::unused`), as the kernel reads them before
/// the module's handler runs.
fn read<T: DeserializeOwned>(list: &Arrangement, seed: &Seed, params: Value) -> Result<T, Refusal> {
    let read = banda_base::decode(params)?;
    seed.unused(list)?;
    Ok(read)
}
