//! The workspaces module: how this machine's Panes are arranged, in the
//! engine, so the window, the CLI and Agents change them alike (ADR 0005,
//! decision 3; ADR 0025, decision 1).
//!
//! It is the machine's, not a Project's: one workspace holds Panes of every
//! Project. Its commands carry what was decided, a place the Person named
//! or a width; where a Pane with no place opens, and which move the row
//! refuses, `placing` decides here, for every caller (ADR 0110), by the
//! Flow and the rules of the Tiling's file, `tiling.toml` ([`tiling`];
//! ADR 0127, decision 4). What
//! depends on the look or the view stays the window's. A change says the
//! whole arrangement after it in one event, so a window that follows
//! draws what the event holds; new args for a Pane, the change made most,
//! say only those, and so does what a Pane said it shows. A command that
//! changes nothing says nothing.
//!
//! What a Pane is called is its own, beside its kind and args, for every
//! client to read (ADR 0143, decision 5): a window says what its Pane
//! says it shows now (`name_pane`), as a terminal its program and folder,
//! and a list and another window read it there. A Pane that said none is
//! named by its kind, which each client knows. An Agent's `panes` says no
//! name: what an Agent sees of a Pane is its kind's to say (`seen`), and
//! a terminal's name is what its Person runs.
//!
//! The arrangement is each device's (ADR 0127, decision 3): a call reads
//! and writes the one of the device whose session it came in, and a
//! change's event names that device, so a window follows only its own.
//! This machine's own window's is the one a program on the machine
//! reaches too, the CLI and an Agent under its pass, which have no
//! device. A device new here starts with one empty workspace, and one
//! removed takes its arrangement with it, and one known by another ID now
//! takes it there: the workspaces hear the devices say so
//! (`removed-devices` in `app.toml`).
//!
//! What an Agent opens shows beside its Thread on every device that shows
//! that Thread: `open_pane` places the Pane in this machine's own
//! window's arrangement as ever, and in each other arrangement kept here
//! that shows the Thread, under one ID, the one it has where an
//! arrangement shows it already, with an event for each that changed.
//! `move_pane` and `close_pane` reach the Pane in each arrangement that
//! has it, and `panes` answers for them together.
//!
//! An Agent arranges through its tools alone (ADR 0032): it sees its
//! Project's Panes, and the other Projects' outlines when its Person lets it;
//! it opens Panes of its Project that run nothing as the Person, given only
//! the args that choose what each shows (ADR 0083, decision 3), and moves
//! and closes only those it opened.
//!
//! An Agent's Pane is placed by each window that shows its Thread (ADR
//! 0120, decision 6). `open_pane` says in the machine's log that the
//! Agent asked, `pane.asked`, beside placing the Pane in the arrangements
//! this engine keeps. A window on
//! another machine that shows the Agent's Thread follows that fact and
//! asks its own engine to place the Pane, `place_asked`: checked there as
//! an Agent's, placed into the Thread's Group, and once, by the position
//! of the other machine's log each arrangement keeps.
//!
//! What a command makes, a Pane, a column, a Group or a workspace, takes
//! an ID derived from the command's ID (`model::Seed`, ADR 0088, decision
//! 11). So the client that sends it knows the IDs before the answer and
//! can draw them at once, two clients never make the same, and a command
//! sent again makes nothing twice: its receipt answers it, and past the
//! receipt the workspaces refuse it while they hold what it made.
//!
//! The arrangement's rules, `placing` and the commands as functions of
//! it are `banda-tiling`'s (`platform/tiling`), a leaf a client runs too; this
//! crate keeps the arrangement, reads `tiling.toml` and holds the Agents
//! behind their walls.

mod agent;
mod arrange;
mod fact;
mod folder;
mod kept;
mod opening;
mod stood;
mod store;
pub use fact::{Aside, Change, Changed, Fact};
pub use stood::{Stood, Word};
pub mod tiling;

pub use banda_tiling::agent::{AgentPane, shows_only};
pub use banda_tiling::model;

use banda_tiling::{closed, commands, placing};

use agent::{ForAgent, SCREEN, seen, unasked};
use banda_kernel::{
    AgentId, Call, DeviceId, Error, Kind, Module, ModuleProject, Nothing, ProjectId, Refusal,
    Right, Scope, Stream, Tool, Wall,
};
pub use commands::{
    Arrange, Fill, Follow, Followed, Height, Maximize, MoveColumn, MovePane, MoveWorkspace,
    NamePane, OneColumn, OneGroup, OnePane, Open, Regroup, ShowAs, Size, Take, Tidy, TileHeight,
    Update,
};
use kept::{keep_aside, load_aside};
use model::{Arrangement, ColumnId, PaneId, Place, Shown, Side, WorkspaceId};
use placing::Facts;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use store::{Whose, load};
use tiling::Tiling;
use ts_rs::TS;
use uuid::Uuid;

/// The name of the listener of what becomes of the devices, which the kernel
/// keeps its place in the log by, and `app.toml` declares what it hears
/// by.
const REMOVED: &str = "removed-devices";

/// The module's settings file in `~/.config/banda` (ADR 0016): the
/// Tiling's, `tiling.toml`. How the Tiling behaves the Person means
/// everywhere, as their keys: it follows them to every machine (ADR 0101,
/// decision 3; ADR 0127, decision 4).
pub const SETTINGS: [banda_look::SettingsFile; 1] =
    [banda_look::SettingsFile::of::<tiling::TilingSettings>()
        .class(banda_look::Class::Shared, &[])];

#[derive(Default)]
pub struct Workspaces {
    cards: opening::Cards,
    /// The Pane kinds that open as a Group of their own, as their window
    /// parts say (ADR 0065, decision 7).
    grouped: BTreeSet<String>,
    /// The Pane kinds that stand on their Project's workspace, as their
    /// window parts say (ADR 0065, decision 9).
    home: BTreeSet<String>,
    /// The Pane kinds that are lists beside other Panes, as their window
    /// parts say (`PaneKind.narrow`).
    narrow: BTreeSet<String>,
    /// The Pane kinds whose close ends what they show, as their window
    /// parts say (`PaneKind.gone`): none of them is kept to come back.
    gone: BTreeSet<String>,
    /// The args that make a Pane the one it is, by its kind, as their
    /// window parts say (`PaneKind.own`).
    own_args: BTreeMap<String, Vec<String>>,
    /// The Pane kinds this build shows for a Project of another machine,
    /// as their window parts say (`PaneKind.elsewhere`).
    elsewhere: BTreeSet<String>,
    /// The kinds of Pane an Agent may open, as their Apps say; an App's
    /// screen is one beside them.
    agent: Vec<AgentPane>,
    /// Reads this machine's copy of the Tiling's file; none, the Flow
    /// `free` and no rule.
    tiling: Option<Box<dyn Fn() -> Tiling + Send + Sync>>,
    /// Whether a device is this machine's own window, as the machine's
    /// devices say; none, no device is.
    own: Option<Box<dyn Fn(DeviceId) -> bool + Send + Sync>>,
}

impl Workspaces {
    /// Workspaces that know no kind of Pane to open as a Group of its own.
    pub fn new() -> Self {
        Self::default()
    }

    /// The kinds of Pane an Agent may open, each with its App's rule,
    /// beside an App's screen.
    pub fn agent_panes(mut self, panes: impl IntoIterator<Item = AgentPane>) -> Self {
        self.agent = panes.into_iter().collect();
        self
    }

    /// The kinds of Pane an Agent may open, the platform's own first: no
    /// App's kind stands in for it.
    pub(crate) fn agents(&self) -> impl Iterator<Item = &AgentPane> {
        [&SCREEN].into_iter().chain(&self.agent)
    }

    /// The kind of a Pane an Agent may open, as its App says it. Refuses
    /// one no Agent may: of a kind no App says an Agent may, or with args
    /// its kind's rule refuses.
    pub(crate) fn an_agents(&self, kind: &str, args: &Value) -> Result<&AgentPane, Refusal> {
        let Some(pane) = self.agents().find(|pane| pane.kind == kind) else {
            let kinds: Vec<_> = self.agents().map(|pane| pane.kind).collect();
            return Err(Refusal::forbidden(format!(
                "An Agent opens only {}: they run nothing as your Person.",
                kinds.join(", ")
            )));
        };
        (pane.opens)(args)?;
        Ok(pane)
    }

    /// Each kind that shows a folder, by the arg it names one by.
    pub(crate) fn folders(&self) -> folder::Folders {
        self.agents()
            .filter_map(|kind| Some((kind.kind, kind.folder?.0)))
            .collect()
    }

    /// The args of a Pane a caller behind `wall` sees whole: as its kind
    /// says an Agent of the wall's Project sees them, and whole when it
    /// says nothing. The Person sees every Pane's whole.
    pub(crate) fn args_seen(&self, wall: Option<Wall>, shows: &Shown) -> Value {
        let seen = self.agents().find(|pane| pane.kind == shows.kind);
        match (wall, seen.and_then(|pane| pane.seen)) {
            (Some(wall), Some(seen)) => seen(&shows.args, wall.project),
            _ => shows.args.clone(),
        }
    }

    /// The kinds of Pane that stand on their Project's workspace.
    pub fn home_kinds(mut self, kinds: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.home = kinds.into_iter().map(Into::into).collect();
        self
    }

    /// Whether `project` is of no Project, as this machine knows it: a
    /// draft stands in the machine's own ID. None for a Project it does not
    /// know, another machine's.
    pub(crate) async fn scratch(
        &self,
        call: &Call,
        project: banda_kernel::ProjectId,
    ) -> Option<bool> {
        if project == call.project().id() {
            return Some(true);
        }
        call.scratch(project).await
    }

    /// What this machine places a Pane by, and refuses a move by, read
    /// before the change, as it cannot wait (ADR 0110, decision 5).
    pub(crate) fn facts(&self) -> Facts {
        let unsaid = || Tiling {
            flow: tiling::Flow::Free,
            ..Tiling::default()
        };
        let Tiling {
            flow,
            rules,
            columns,
        } = self.tiling.as_ref().map_or_else(unsaid, |read| read());
        Facts {
            flow: flow.into(),
            home: self.home.clone(),
            leads: self.grouped.clone(),
            rules,
            narrow: self.narrow.clone(),
            gone: self.gone.clone(),
            own: self.own_args.clone(),
            // Narrowest first, as the file resolves them. Any other
            // column that names no width is each client's to draw, from
            // `default` and `alone`, by what stands beside it.
            narrowest: columns.presets.into_iter().next(),
        }
    }

    /// The kinds of Pane this build shows for a Project of another
    /// machine: only such a one is placed for another machine's Agent
    /// (ADR 0120, decision 6).
    pub fn elsewhere_kinds(mut self, kinds: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.elsewhere = kinds.into_iter().map(Into::into).collect();
        self
    }

    /// The kinds of Pane that are lists beside other Panes: a new column
    /// for one opens at the narrowest of the Tiling's widths, whoever
    /// opens it.
    pub fn narrow_kinds(mut self, kinds: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.narrow = kinds.into_iter().map(Into::into).collect();
        self
    }

    /// The kinds of Pane whose close ends what they show, as a terminal's
    /// ends its program: a closed Pane of one does not come back.
    pub fn gone_kinds(mut self, kinds: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.gone = kinds.into_iter().map(Into::into).collect();
        self
    }

    /// The args that make a Pane the one it is, by its kind: two
    /// arrangements that join show the Person no second one.
    pub fn own_args(mut self, own: BTreeMap<String, Vec<String>>) -> Self {
        self.own_args = own;
        self
    }

    /// Where this machine's copy of the Tiling's file is read from: its
    /// Flow, its widths and its rules by kind of Pane (ADR 0110, decision 5; ADR 0127,
    /// decision 4).
    pub fn tiling(mut self, read: impl Fn() -> Tiling + Send + Sync + 'static) -> Self {
        self.tiling = Some(Box::new(read));
        self
    }

    /// Which devices are this machine's own window, as it paired itself:
    /// they share one arrangement, with the programs on the machine.
    pub fn own_window(mut self, own: impl Fn(DeviceId) -> bool + Send + Sync + 'static) -> Self {
        self.own = Some(Box::new(own));
        self
    }

    /// Whose arrangement `call` reads and writes: that of the device where
    /// its Person is ([`Call::person_at`]), at the door or for `banda`;
    /// else this machine's own window's, as for the window itself and an
    /// Agent (ADR 0127, decision 3).
    pub(crate) fn whose(&self, call: &Call) -> Whose {
        let own = |device: &DeviceId| self.own.as_ref().is_some_and(|own| own(*device));
        Whose(call.person_at().filter(|device| !own(device)))
    }

    /// The kinds of Pane that open as a Group of their own, as a Thread
    /// does, whoever opens them: the engine reads them from the window
    /// parts (`PaneKind.grouped`), so the workspaces name no App for it.
    pub fn grouped_kinds(mut self, kinds: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.grouped = kinds.into_iter().map(Into::into).collect();
        self
    }
}

banda_kernel::methods! {
    Workspaces(Call) as "WorkspacesMethods" in "workspaces/" facts Fact {
        /// The workspaces from the top down, at the log's position: a
        /// window draws them, then follows the module's events.
        call list(Nothing) -> Arranged, Read;
        /// Held while this device draws cards. A Pane an Agent opens left
        /// or right of its own Task goes into the Task's Group here.
        stream cards(Nothing) -> bool, Read;
        /// Shows a Pane of a Project at a place, or instead of another, and
        /// names it. One shown already stays where it is, and is named.
        /// With no place it goes where the Flow says, by the Pane it is
        /// opened from, for the window, a program and `banda` alike (ADR
        /// 0110, decision 4). A rule of its kind in `tiling.toml` says
        /// how wide its new column is, and may say where it opens.
        command open(Open) -> Opened, Write;
        /// Closes a Pane; its column goes when it was the last there. What
        /// one in a Group showed is kept for `reopen`, in place of what its
        /// Group kept before, unless it is a Task's own Pane or of a kind
        /// whose close ends what it shows, as a terminal's.
        command close(OnePane) -> Done, Write;
        /// Brings back the Pane a Group closed last, as a new Pane in that
        /// Group, with the name it had. What the Group kept is forgotten
        /// then, as it is when the Group goes and once a Pane shows the
        /// same again. Refused where the Group kept none.
        command reopen(OneGroup) -> Opened, Write;
        /// Keeps new args for a Pane, which stays where it is.
        command update(Update) -> Done, Write;
        /// Keeps what a Pane said it shows now, a title and a quieter
        /// detail, for every client to call it by; with none, forgets
        /// it, and its kind names it (ADR 0143, decision 5).
        command name_pane(NamePane) -> Done, Write;
        /// Moves a Pane to a place, counted as if it had left its own. In
        /// the row, never onto another Project's workspace: the window,
        /// an Agent and `banda` are refused alike (ADR 0110, decision 8).
        command move_pane(MovePane) -> Done, Write;
        /// Moves a column, its Panes and all, to a workspace, where the
        /// row lets it go, as `move_pane`.
        command move_column(MoveColumn) -> Done, Write;
        /// Moves a workspace, its columns and all, up or down; never under
        /// the empty one at the bottom.
        command move_workspace(MoveWorkspace) -> Done, Write;
        /// Gives a column its width; it no longer takes the whole screen.
        command size(Size) -> Done, Write;
        /// Gives a Pane its share of its column's height; left out, an
        /// even one.
        command height(Height) -> Done, Write;
        /// Gives the upper tile of a Group's side panel, in the new
        /// window's card, its share of the panel's height; left out, half.
        command tile_height(TileHeight) -> Done, Write;
        /// Makes every Pane of a column as high as the others.
        command even(OneColumn) -> Done, Write;
        /// Whether a column takes the whole screen.
        command maximize(Maximize) -> Done, Write;
        /// Shows a column's Panes one above another or as a Deck.
        command display(ShowAs) -> Done, Write;
        /// Starts a Group of a column alone, for others to join (ADR 0065).
        command group(OneColumn) -> Done, Write;
        /// A column in a Group leaves it that way; one in none joins the
        /// Group beside it that way.
        command regroup(Regroup) -> Done, Write;
        /// Moves the Group a column is in, its columns all, to a workspace,
        /// where the row lets it go, as `move_pane`: it moves as its
        /// Agent's Thread's Project, else as its first Pane's.
        command move_group(MoveColumn) -> Done, Write;
        /// Whether a column's Group takes the whole screen.
        command fill(Fill) -> Done, Write;
        /// Lets every empty workspace go but the one the Person looks at
        /// and the last.
        command tidy(Tidy) -> Done, Write;
        /// Puts every Pane where the row would have opened it: on its
        /// Project's workspace, the Person's own columns in no Group first
        /// and the rest last, or of no Project on a free one (ADR 0102,
        /// decisions 7 and 9; ADR 0134, decision 3).
        command arrange(Arrange) -> Done, Write;
        /// A Thread moved to another Project, on this machine or another:
        /// its Pane and the Panes of its Group are put again on that
        /// Project, each as its App says for its kind (ADR 0150, decisions
        /// 6 to 8). A window that shows the Thread asks once it hears that
        /// it left. Once it followed, no Pane shows the Thread where it
        /// was, so a second window's ask changes nothing.
        command follow(Follow) -> Done, Write;
        /// Puts a window's arrangement over the engine's, once (ADR 0025,
        /// decision 2).
        command take(Take) -> Done, Write;
        /// Sets the workspaces aside, for a window that broke on them, and
        /// leaves one empty workspace (ADR 0039, decision 2). Those set
        /// aside before stay, with these after them.
        command set_aside(Nothing) -> Done, Write;
        /// Brings the workspaces set aside back, after the ones there are
        /// now.
        command bring_back(Nothing) -> Done, Write;
        /// Where a Pane of another machine's arrangement stands, said by
        /// that machine in its own name (ADR 0182): `pane.shown` or
        /// `pane.left` here, with the machine its key proved. Refused to
        /// any other caller.
        command stood(Word) -> Done, Write;
        /// Puts the workspaces back as they stood before the last Arrange
        /// by Project, while they still stand as it left them (ADR 0102,
        /// decision 9). Each Pane keeps the args it has now.
        command unarrange(Nothing) -> Done, Write;
        /// The Panes on the workspaces, from the top down and from the
        /// left: your Project's with their args, a browser's with the ids
        /// of the machine's tabs it shows alone, and, when your Person lets
        /// you see the other Projects, theirs without. `yours` marks the
        /// ones you opened, which alone you move and close.
        call panes(Nothing) -> Vec<SeenWorkspace>, Read, tool "panes";
        /// Opens a Pane of your Project for your Person to see: one of its
        /// Tasks (`agents.task`, args `{"thread": "<id>"}` alone, an ID
        /// `tasks` lists; `send` starts a Task), the Diff (`git.diff`,
        /// args `{"scope": {"kind": "changes"}}`, or `uncommitted`,
        /// `unstaged`, `staged`, `{"kind": "commit", "sha": "<sha>"}` or
        /// `{"kind": "turn", "thread": "<id>", "turn": "<id>"}`, with
        /// `"file": "<path>"` to show one), a file (`files.file`, args
        /// `{"path": "<path>", "line": <n>}` alone), Files on a folder of
        /// your Project (`files.tree`, args `{"dir": "<path>"}`, with
        /// `"selected": "<name>"` to pick a row in it), or an App's screen
        /// (`apps.view`, args `{"app": "<id>", "view": "<name>"}`, with
        /// `"args": {…}` when the view takes any), or a terminal with a
        /// shell line typed at its prompt, which your Person runs with
        /// Enter (`terminal.terminal`, args `{"line": "<line>"}` alone, of
        /// one line): for a command only they can run, as one with
        /// `sudo`. A web page opens with `browser_open`, and its tab
        /// shows beside your Task.
        /// Only the args that choose what a Pane shows are yours to give;
        /// the rest are your Person's. Beside a Pane `panes` lists; left
        /// out, right of your Task, in its Group, when your Task is
        /// shown, else last on your Project's workspace, or beside your
        /// Project's Panes when it has none. A Task opens as a Group of
        /// its own; left out, last on your Project's workspace or beside
        /// your Project's Panes, never in your Task's. One shown already,
        /// a Task's by its ID, stays where it is, and is named. It takes
        /// no focus; the Person sees a mark on it until they look.
        command open_pane(OpenPane) -> Opened, Write, tool "open_pane";
        /// Moves a Pane you opened beside another that `panes` lists. When
        /// each Project has its own workspace, never onto another
        /// Project's.
        command move_own(MoveOwn) -> Done, Write, tool "move_pane";
        /// Closes a Pane you opened.
        command close_own(OnePane) -> Done, Write, tool "close_pane";
        /// Places here a Pane an Agent of another machine opened there,
        /// as that machine's `pane.asked` says it: a window that shows the
        /// Agent's Thread sends it, for the Person. Checked as an Agent's
        /// own `open_pane` is, and the kind must be one this build shows
        /// for another machine's Project. It goes into the Thread's Group
        /// by the Flow, takes no focus and is marked. Nothing is placed
        /// where the Thread is not shown, nor for a position of that
        /// machine's log placed through already: each arrangement keeps
        /// the last per machine, so two windows of one device that hear
        /// one fact place it once, and each device places it in its own. A
        /// window follows another machine's facts from the moment it
        /// shows one of its Threads, and asks for none before it (ADR
        /// 0120, decision 6).
        command place_asked(PlaceAsked) -> Placed, Write;
    }
}

/// A workspace as an Agent sees it: only the columns with a Pane it sees.
#[derive(Serialize, TS)]
#[ts(export_to = "workspaces/")]
pub struct SeenWorkspace {
    pub id: WorkspaceId,
    pub columns: Vec<SeenColumn>,
}

#[derive(Serialize, TS)]
#[ts(export_to = "workspaces/")]
pub struct SeenColumn {
    pub id: ColumnId,
    pub panes: Vec<SeenPane>,
}

#[derive(Serialize, TS)]
#[ts(export_to = "workspaces/")]
pub struct SeenPane {
    pub id: PaneId,
    pub project: banda_kernel::ProjectId,
    pub kind: String,
    /// Its args, for a Pane of your Project, a browser's with the ids of
    /// the machine's tabs it shows alone; none for another Project's.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub args: Option<Value>,
    /// You opened it.
    pub yours: bool,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct OpenPane {
    /// The kind: `agents.task`, `git.diff`, `files.file`, `files.tree`,
    /// `apps.view` or `terminal.terminal`.
    pub kind: String,
    /// The kind's own, an object, only those that choose what it shows:
    /// a Task's ID alone for a Task's Pane, a path and a line alone for a
    /// file, a folder of your Project for Files, a line alone for a
    /// terminal.
    #[schemars(with = "serde_json::Map<String, Value>")]
    pub args: Value,
    /// A Pane `panes` lists, to open it beside. Left out, right of your
    /// Task, in its Group, when your Task is shown, else last on your
    /// Project's workspace, or beside your Project's Panes when it has
    /// none; a Task, last on that workspace or beside those Panes.
    #[serde(default)]
    #[ts(optional)]
    pub beside: Option<Beside>,
}

#[derive(Clone, Copy, Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Beside {
    /// The Pane's ID, as `panes` lists it.
    pub pane: PaneId,
    /// `left` or `right`: a column of its own; `above` or `below`: in
    /// that Pane's column.
    pub side: Side,
}

impl Beside {
    /// Its place, by a Pane the caller behind `wall` sees.
    fn place(&self, list: &Arrangement, wall: Wall) -> Result<Place, Refusal> {
        seen(list, wall, self.pane)?;
        Ok(Place::Beside {
            pane: self.pane,
            side: self.side,
        })
    }
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct MoveOwn {
    /// A Pane you opened.
    pub pane: PaneId,
    /// Where it goes.
    pub beside: Beside,
}

/// The arrangement, and the log's position it is current at.
#[derive(Serialize, TS)]
#[ts(export_to = "workspaces/")]
pub struct Arranged {
    #[ts(type = "number")]
    pub at: i64,
    pub workspaces: Arrangement,
    /// What is set aside, if anything is.
    pub aside: Option<Aside>,
    /// The device whose arrangement it is, as each change of it names it;
    /// left out, this machine's own window's.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<DeviceId>,
}

/// The fact `pane.asked`: an Agent opened a Pane with `open_pane`, said
/// in the machine's log for the windows of other machines that show its
/// Thread (ADR 0120, decision 6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "workspaces/")]
pub struct PaneAsked {
    /// The Thread the Agent's pass was made for.
    #[ts(type = "string")]
    pub thread: Uuid,
    pub project: ProjectId,
    pub kind: String,
    pub args: Value,
    /// The Pane of this machine's arrangement it was opened beside, when
    /// the Agent named one: another machine's arrangement has no such
    /// Pane, and places by the Flow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub beside: Option<AskedBeside>,
}

/// Where an Agent asked for its Pane, as `pane.asked` keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export_to = "workspaces/")]
pub struct AskedBeside {
    pub pane: PaneId,
    pub side: Side,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct PlaceAsked {
    /// The machine whose log said it, by its ID.
    pub from: ProjectId,
    /// The fact's position in that machine's log.
    #[ts(type = "number")]
    pub at: i64,
    /// The Agent that asked: the fact's author.
    pub by: AgentId,
    /// The Agent's Thread: the Pane goes into its Group.
    #[ts(type = "string")]
    pub thread: Uuid,
    /// The Agent's Project, of that machine.
    pub project: ProjectId,
    pub kind: String,
    #[schemars(with = "serde_json::Map<String, Value>")]
    pub args: Value,
    /// Its Project is of no Project on that machine: the window says it
    /// of another machine's, as `open` takes it (ADR 0110, decision 6).
    /// Left out, a Project's.
    #[serde(default)]
    #[ts(optional)]
    pub scratch: Option<bool>,
}

/// What `place_asked` answers.
#[derive(Serialize, Deserialize, TS)]
#[ts(export_to = "workspaces/")]
pub struct Placed {
    /// The Pane placed or shown already; left out where its Thread is not
    /// shown here, or the position was placed through before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pane: Option<PaneId>,
    /// Whether it is a new one.
    pub new: bool,
}

#[derive(Serialize, Deserialize, TS)]
#[ts(export_to = "workspaces/")]
pub struct Opened {
    /// The Pane: a new one's ID is derived from the command's ID
    /// (`model::Seed`), so the client that sent it knows it before this
    /// answer. One an Agent opens that another device shows already
    /// takes the ID it has there.
    pub pane: PaneId,
    /// False when the workspaces showed it already.
    pub new: bool,
}

/// What a change answers: nothing of its own, as the kernel's answer
/// carries where its event stands in the log (ADR 0082, decision 4).
/// Braced, so it is `{}`, not null: a window takes any answer as the
/// change done.
#[derive(Serialize, Deserialize, TS)]
#[ts(export_to = "workspaces/")]
pub struct Done {}

#[async_trait::async_trait]
impl Module for Workspaces {
    fn name(&self) -> &'static str {
        "workspaces"
    }

    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        // One row keeps a whole arrangement, and whether a window's was
        // taken.
        &[
            "CREATE TABLE workspaces_arrangement (
               one INTEGER PRIMARY KEY CHECK (one = 1),
               workspaces TEXT NOT NULL,
               taken INTEGER NOT NULL DEFAULT 0
           )",
            // The workspaces set aside, when a window broke on them.
            "ALTER TABLE workspaces_arrangement ADD COLUMN aside TEXT",
            // The last Arrange by Project, before it and after it, while
            // Undo may put it back.
            "ALTER TABLE workspaces_arrangement ADD COLUMN arranged TEXT",
            // The position of each other machine's log its Agents' Panes
            // were placed through (ADR 0120, decision 6).
            "CREATE TABLE workspaces_asked (
               machine TEXT PRIMARY KEY,
               at INTEGER NOT NULL
           )",
            // An arrangement for each device (ADR 0127, decision 3), with
            // its own Undo and what it placed through. The one there was
            // is this machine's own window's. The tables they were kept
            // in stay, empty: a module's step drops none.
            "CREATE TABLE workspaces_arrangements (
               device TEXT PRIMARY KEY,
               workspaces TEXT NOT NULL,
               taken INTEGER NOT NULL DEFAULT 0,
               aside TEXT,
               arranged TEXT
           );
           INSERT INTO workspaces_arrangements
             SELECT 'here', workspaces, taken, aside, arranged FROM workspaces_arrangement;
           DELETE FROM workspaces_arrangement;
           CREATE TABLE workspaces_placed (
               device TEXT NOT NULL,
               machine TEXT NOT NULL,
               at INTEGER NOT NULL,
               PRIMARY KEY (device, machine)
           );
           INSERT INTO workspaces_placed SELECT 'here', machine, at FROM workspaces_asked;
           DELETE FROM workspaces_asked;",
            stood::THEIRS,
            stood::WAS,
        ]
    }

    fn manifest(&self) -> &'static str {
        include_str!("../../app.toml")
    }

    /// The first arrangement of this machine's own window, one empty
    /// workspace, made once, so its ID holds from the first read. And it
    /// hears what becomes of the devices and machines from here on, from
    /// where it last heard.
    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        project
            .write(|tx| {
                tx.sql().execute(
                    "INSERT OR IGNORE INTO workspaces_arrangements (device, workspaces)
                     VALUES (?1, ?2)",
                    [
                        Whose::HERE.row(),
                        serde_json::to_string(&model::start_at(WorkspaceId::new()))?,
                    ],
                )?;
                Ok(())
            })
            .await?;
        let heard = project.listen(REMOVED, project.hears(REMOVED)?).await?;
        tokio::spawn(stood::follow(heard, self.facts()));
        Ok(())
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn arrives(&self, method: &str) -> banda_kernel::Arrives {
        match method {
            "stood" => banda_kernel::Arrives::FromMachines,
            _ => banda_kernel::Arrives::Not,
        }
    }

    /// A word of where a Pane stands, carried to the machine of its
    /// Project, 7 days at most (ADR 0106, decision 4), each Pane's in
    /// order for each Project.
    async fn run(
        &self,
        project: ModuleProject,
        effect: banda_kernel::Effect,
    ) -> banda_kernel::Outcome {
        stood::carry(project, effect.payload).await
    }

    /// One cut short by a restart goes again: it is delivered once.
    fn on_restart(&self, _kind: &str) -> banda_kernel::OnRestart {
        banda_kernel::OnRestart::Replay
    }

    fn retry(&self, _kind: &str) -> banda_kernel::Retry {
        banda_kernel::Retry::within(stood::KEPT)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    fn tools(&self) -> Vec<Tool> {
        Self::method_tools(self.name())
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::{Sight, sight};
    use crate::kept::{load_arranged, parsed};
    use banda_kernel::ProjectId;
    use model::{Opening, Seed};
    use serde_json::json;

    #[test]
    fn a_wall_shows_its_project_whole_and_the_others_only_when_let() {
        let mut list = model::start_at(WorkspaceId::new());
        let (mine, other) = (ProjectId::new(), ProjectId::new());
        let shown = |project, n: u32| Shown {
            project,
            kind: "a.a".into(),
            args: json!({ "n": n }),
        };
        let mut open = |opening| {
            let seed = Seed::of(&Uuid::now_v7().to_string());
            model::open(&mut list, opening, &seed).unwrap()
        };
        let a = open(Opening::of(shown(mine, 1)));
        let b = open(Opening::of(shown(other, 2)));
        let agent = AgentId::new();
        let c = open(Opening {
            by: Some(agent),
            ..Opening::of(shown(mine, 3))
        });
        let walled = Wall {
            project: mine,
            sees_others: false,
        };
        let let_see = Wall {
            sees_others: true,
            ..walled
        };
        let pane = |id| model::panes(&list).find(|p| p.id == id).unwrap();
        assert_eq!(sight(None, pane(b)), Sight::Whole);
        assert_eq!(sight(Some(walled), pane(a)), Sight::Whole);
        assert_eq!(sight(Some(walled), pane(b)), Sight::Hidden);
        assert_eq!(sight(Some(let_see), pane(b)), Sight::Outline);
        assert!(seen(&list, walled, b).is_err());
        assert!(seen(&list, let_see, b).is_ok());
        assert_eq!(seen(&list, walled, c).unwrap().by, Some(agent));
    }

    #[test]
    fn a_pane_new_here_takes_the_id_it_has_elsewhere_unless_another_pane_holds_it() {
        let project = ProjectId::new();
        let shown = |n: u32| Shown {
            project,
            kind: "a.a".into(),
            args: json!({ "n": n }),
        };
        let opening = ForAgent {
            shows: shown(1),
            facts: Workspaces::new().facts(),
            grouped: false,
            scratch: false,
            thread: None,
            by: AgentId::new(),
            file: None,
            given: None,
            near: None,
        };
        let seed = || Seed::of(&Uuid::now_v7().to_string());
        let elsewhere = PaneId::new();
        let mut list = model::start_at(WorkspaceId::new());
        let opened = opening.open(&mut list, None, Some(elsewhere), &seed());
        assert_eq!(opened.unwrap(), (elsewhere, true));
        // An arrangement that holds the ID for another Pane, as one whose
        // args changed here alone: the new one takes the command's.
        let mut list = model::start_at(WorkspaceId::new());
        let other = model::open(&mut list, Opening::of(shown(2)), &seed()).unwrap();
        let seed = seed();
        let opened = opening.open(&mut list, None, Some(other), &seed);
        assert_eq!(opened.unwrap(), (seed.pane(), true));
        assert_eq!(model::panes(&list).count(), 2);
    }

    #[test]
    fn a_projects_own_group_kept_before_adr_0134_reads_as_columns_in_no_group() {
        let (own, thread) = (model::GroupId::new(), model::GroupId::new());
        let project = ProjectId::new();
        let column = |n: u32, group: model::GroupId| {
            json!({
                "id": ColumnId::new(),
                "panes": [{ "id": PaneId::new(), "project": project, "kind": "a.a", "args": { "n": n } }],
                "group": group,
            })
        };
        let kept = json!([{
            "id": WorkspaceId::new(),
            "columns": [column(1, own), column(2, own), column(3, thread)],
            "project": project,
            "own": own,
        }]);
        let list = parsed(&kept.to_string()).unwrap();
        let groups: Vec<_> = list[0].columns.iter().map(|c| c.group).collect();
        assert_eq!(groups, [None, None, Some(thread)]);
        let order: Vec<_> = (list[0].columns.iter())
            .map(|c| c.panes[0].shows.args["n"].clone())
            .collect();
        assert_eq!(order, [json!(1), json!(2), json!(3)]);
        assert_eq!(list[0].project, Some(project));
    }

    #[test]
    fn the_one_arrangement_there_was_becomes_this_machines_own_windows() {
        let sql = rusqlite::Connection::open_in_memory().unwrap();
        let steps = Workspaces::new().migrations();
        let (before, by_device) = steps.split_at(4);
        for step in before {
            sql.execute_batch(step).unwrap();
        }
        let kept = model::start_at(WorkspaceId::new());
        let text = serde_json::to_string(&kept).unwrap();
        let arranged = json!({ "before": kept, "after": kept }).to_string();
        sql.execute(
            "INSERT INTO workspaces_arrangement (one, workspaces, taken, aside, arranged)
             VALUES (1, ?1, 1, ?1, ?2)",
            [&text, &arranged],
        )
        .unwrap();
        let arc = ProjectId::new().to_string();
        sql.execute("INSERT INTO workspaces_asked VALUES (?1, 7)", [&arc])
            .unwrap();
        for step in by_device {
            sql.execute_batch(step).unwrap();
        }

        assert_eq!(load(&sql, Whose::HERE).unwrap(), kept);
        assert_eq!(load_aside(&sql, Whose::HERE).unwrap(), kept);
        assert_eq!(
            load_arranged(&sql, Whose::HERE).unwrap().unwrap().before,
            kept
        );
        let (taken, at): (bool, i64) = sql
            .query_row(
                "SELECT taken, at FROM workspaces_arrangements JOIN workspaces_placed USING (device)
                 WHERE device = 'here' AND machine = ?1",
                [&arc],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!((taken, at), (true, 7));
        // Another device has none of it.
        let tab = Whose(Some(DeviceId::new()));
        assert_eq!(load(&sql, tab).unwrap().len(), 1);
        assert_ne!(load(&sql, tab).unwrap(), kept);
        assert_eq!(load_aside(&sql, tab).unwrap(), []);
        assert!(load_arranged(&sql, tab).unwrap().is_none());
    }
}
