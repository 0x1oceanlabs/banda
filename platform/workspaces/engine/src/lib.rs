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
//! removed takes its arrangement with it: the workspaces hear the devices
//! say so (`removed-devices` in `app.toml`).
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

mod folder;
mod kept;
mod stood;
pub use stood::Word;
pub mod tiling;

pub use banda_tiling::agent::{AgentPane, shows_only};
pub use banda_tiling::model;

use banda_tiling::{commands, placing};

use banda_kernel::{
    AgentId, Call, DeviceId, Error, Kind, Module, ModuleProject, Nothing, Participant, ProjectId,
    Reach, Refusal, Right, Scope, Tool, Tx, Wall,
};
pub use commands::{
    Arrange, Fill, Follow, Followed, Height, Maximize, MoveColumn, MovePane, MoveWorkspace,
    NamePane, OneColumn, OneGroup, OnePane, Open, Regroup, ShowAs, Size, Take, Tidy, Update,
};
use kept::{parsed, read};
use model::{Arrangement, ColumnId, Named, Opening, PaneId, Place, Seed, Shown, Side, WorkspaceId};
use placing::{Asked, By, Facts};
use rusqlite::OptionalExtension;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::BTreeSet;
use tiling::Tiling;
use ts_rs::TS;
use uuid::Uuid;

/// The version of every event this module writes.
pub const VERSION: u32 = 1;

/// The name of the listener of the devices removed, which the kernel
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
    fn agents(&self) -> impl Iterator<Item = &AgentPane> {
        [&SCREEN].into_iter().chain(&self.agent)
    }

    /// The kind of a Pane an Agent may open, as its App says it. Refuses
    /// one no Agent may: of a kind no App says an Agent may, or with args
    /// its kind's rule refuses.
    fn an_agents(&self, kind: &str, args: &Value) -> Result<&AgentPane, Refusal> {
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
    fn folders(&self) -> folder::Folders {
        self.agents()
            .filter_map(|kind| Some((kind.kind, kind.folder?.0)))
            .collect()
    }

    /// The args of a Pane a caller behind `wall` sees whole: as its kind
    /// says an Agent of the wall's Project sees them, and whole when it
    /// says nothing. The Person sees every Pane's whole.
    fn args_seen(&self, wall: Option<Wall>, shows: &Shown) -> Value {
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
    async fn scratch(&self, call: &Call, project: banda_kernel::ProjectId) -> Option<bool> {
        if project == call.project().id() {
            return Some(true);
        }
        call.scratch(project).await
    }

    /// What this machine places a Pane by, and refuses a move by, read
    /// before the change, as it cannot wait (ADR 0110, decision 5).
    fn facts(&self) -> Facts {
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

    /// Whose arrangement `call` reads and writes: its device's, or with
    /// none this machine's own window's, as for the window itself and for
    /// a program on the machine (ADR 0127, decision 3).
    fn whose(&self, call: &Call) -> Whose {
        let own = |device: &DeviceId| self.own.as_ref().is_some_and(|own| own(*device));
        Whose(call.device().filter(|device| !own(device)))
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
    Workspaces(Call) as "WorkspacesMethods" in "workspaces/" {
        /// The workspaces from the top down, at the log's position: a
        /// window draws them, then follows the module's events.
        call list(Nothing) -> Arranged, Read;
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

/// An App's screen, the platform's own kind: the one an Agent opens
/// whatever Apps this engine has.
const SCREEN: AgentPane = AgentPane {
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

/// Writes whole, from the Copy the caller's session works in, the path a
/// kind names its file by, where it is relative (`AgentPane.file`; ADR
/// 0145, decision 10): the window reads a relative one from the Project's
/// folder. Joined, not held there, as no Project holds such a path. One
/// from the root, one from a session in no Copy, and one whose Copy is
/// gone stay as given.
async fn from_its_copy(call: &Call, kind: &AgentPane, args: &mut Value) {
    let (Some(arg), Some(_)) = (kind.file, call.works_in()) else {
        return;
    };
    let Some(path) = args.get(arg).and_then(Value::as_str) else {
        return;
    };
    let asked = std::path::Path::new(path);
    if asked.has_root() || asked.is_absolute() {
        return;
    }
    let Ok(copy) = Reach::of_machine(call, ".").await else {
        return;
    };
    args[arg] = copy.into_path().join(asked).display().to_string().into();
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
enum Sight {
    /// All of it: the owner, or an Agent of its Project.
    Whole,
    /// Where it is and what it is, not its args: an Agent of another
    /// Project whose Person lets it see the others.
    Outline,
    /// Nothing: behind the wall.
    Hidden,
}

/// How much of `pane` a caller behind `wall` sees.
fn sight(wall: Option<Wall>, pane: &model::Pane) -> Sight {
    match wall {
        None => Sight::Whole,
        Some(wall) if wall.project == pane.shows.project => Sight::Whole,
        Some(wall) if wall.sees_others => Sight::Outline,
        Some(_) => Sight::Hidden,
    }
}

/// The Pane `pane`, when a caller behind `wall` sees it; a Pane it does
/// not is as if the workspaces did not show it.
fn seen(list: &Arrangement, wall: Wall, pane: PaneId) -> Result<&model::Pane, Refusal> {
    model::panes(list)
        .find(|other| other.id == pane && sight(Some(wall), other) != Sight::Hidden)
        .ok_or_else(no_such_pane)
}

fn no_such_pane() -> Refusal {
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

/// The workspaces set aside, as the Person is told of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "workspaces/")]
pub struct Aside {
    pub workspaces: u32,
    pub panes: u32,
}

impl Aside {
    fn of(list: &Arrangement) -> Option<Aside> {
        let panes = model::panes(list).count() as u32;
        let workspaces = list.iter().filter(|w| !w.columns.is_empty()).count() as u32;
        (panes > 0).then_some(Aside { workspaces, panes })
    }
}

/// What the module's events hold: the arrangement after it, or, for
/// `updated`, a Pane's new args, and for `named`, what it said it shows;
/// and the device whose arrangement
/// changed, left out for this machine's own window's.
#[derive(Serialize, TS)]
#[ts(export, export_to = "workspaces/")]
pub struct Changed {
    #[serde(flatten)]
    pub change: Change,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<DeviceId>,
}

/// What changed in an arrangement, as its event says it.
#[derive(Serialize, TS)]
#[serde(untagged)]
#[ts(export_to = "workspaces/")]
pub enum Change {
    /// The arrangement after the workspaces were set aside or came back,
    /// and what is aside now.
    Aside {
        workspaces: Arrangement,
        aside: Option<Aside>,
    },
    Whole {
        workspaces: Arrangement,
    },
    Args {
        pane: PaneId,
        args: Value,
    },
    Named {
        pane: PaneId,
        named: Option<Named>,
    },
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
        ]
    }

    fn manifest(&self) -> &'static str {
        include_str!("../../app.toml")
    }

    /// The first arrangement of this machine's own window, one empty
    /// workspace, made once, so its ID holds from the first read. And it
    /// hears the devices removed from here on, from where it last heard.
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
        tokio::spawn(stood::forget(heard));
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
    /// Project, 7 days at most (ADR 0106, decision 4), each Pane's in order.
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
}

impl Workspaces {
    async fn stood(&self, call: Call, word: Word) -> Result<Done, Refusal> {
        stood::hear(call, word).await
    }

    async fn list(&self, call: Call, _: Nothing) -> Result<Arranged, Refusal> {
        let whose = self.whose(&call);
        let (at, (workspaces, aside)) = call
            .project()
            .view(move |sql| Ok((load(sql, whose)?, Aside::of(&load_aside(sql, whose)?))))
            .await?;
        Ok(Arranged {
            at,
            workspaces,
            aside,
            device: whose.0,
        })
    }

    async fn set_aside(&self, call: Call, _: Nothing) -> Result<Done, Refusal> {
        let whose = self.whose(&call);
        let how = move |list: &mut Arrangement, tx: &mut Tx<'_>, seed: &Seed| {
            if model::panes(list).next().is_none() {
                return Ok(());
            }
            let mut aside = load_aside(tx.sql(), whose)?;
            aside.extend(std::mem::replace(list, model::start_from(seed)));
            aside.retain(|w| !w.columns.is_empty());
            keep_aside(tx, whose, &aside)
        };
        self.change(&call, "set_aside", None, Say::Aside, how)
            .await
            .map(|()| Done {})
    }

    async fn bring_back(&self, call: Call, _: Nothing) -> Result<Done, Refusal> {
        let whose = self.whose(&call);
        let how = move |list: &mut Arrangement, tx: &mut Tx<'_>, seed: &Seed| {
            let aside = load_aside(tx.sql(), whose)?;
            if aside.is_empty() {
                return Ok(());
            }
            // The ones there are now first; a Pane shown in both, once.
            let now = std::mem::replace(list, aside);
            model::take(list, now, seed)?;
            keep_aside(tx, whose, &[])
        };
        self.change(&call, "brought_back", None, Say::Aside, how)
            .await
            .map(|()| Done {})
    }

    async fn open(&self, call: Call, mut open: Open) -> Result<Opened, Refusal> {
        folder::with_folder(&self.folders(), &open.shows.kind, &mut open.shows.args)?;
        if self.grouped.contains(&open.shows.kind) {
            open.grouped.get_or_insert(true);
        }
        // Whether its Project is of no Project the engine says itself
        // where it knows the Project, as it says `grouped`: of its own it
        // takes no one's word (ADR 0110, decision 6).
        if let Some(known) = self.scratch(&call, open.shows.project).await {
            open.scratch = Some(known);
        }
        let facts = self.facts();
        let (pane, new) = self
            .change(&call, "opened", None, Say::Whole, move |list, _, seed| {
                Ok(commands::open(list, open, &facts, seed)?)
            })
            .await?;
        Ok(Opened { pane, new })
    }

    async fn close(&self, call: Call, one: OnePane) -> Result<Done, Refusal> {
        let pane = one.pane;
        let facts = self.facts();
        self.done(&call, "closed", pane, Say::Whole, move |list, _, seed| {
            Ok(commands::close(list, pane, &facts, seed)?)
        })
        .await
    }

    async fn reopen(&self, call: Call, one: OneGroup) -> Result<Opened, Refusal> {
        let group = one.group;
        let (pane, new) = self
            .change(&call, "opened", None, Say::Whole, move |list, _, seed| {
                Ok(model::reopen(list, group, seed)?)
            })
            .await?;
        Ok(Opened { pane, new })
    }

    async fn update(&self, call: Call, update: Update) -> Result<Done, Refusal> {
        let Update { pane, mut args } = update;
        let folders = self.folders();
        self.done(
            &call,
            "updated",
            pane,
            Say::Args(pane),
            move |list, _, _| {
                folder::of_pane(&folders, list, pane, &mut args)?;
                Ok(model::update(list, pane, args)?)
            },
        )
        .await
    }

    async fn name_pane(&self, call: Call, name: NamePane) -> Result<Done, Refusal> {
        let NamePane { pane, named } = name;
        self.done(&call, "named", pane, Say::Named(pane), move |list, _, _| {
            Ok(model::name(list, pane, named)?)
        })
        .await
    }

    async fn move_pane(&self, call: Call, moving: MovePane) -> Result<Done, Refusal> {
        let facts = self.facts();
        let pane = moving.pane;
        self.done(&call, "moved", pane, Say::Whole, move |list, _, seed| {
            Ok(commands::move_pane(list, moving, &facts, seed)?)
        })
        .await
    }

    async fn move_column(&self, call: Call, moving: MoveColumn) -> Result<Done, Refusal> {
        self.moving(call, moving, false).await
    }

    /// Moves a column, or with `whole` the Group it is in, where the row
    /// lets it go.
    async fn moving(&self, call: Call, moving: MoveColumn, whole: bool) -> Result<Done, Refusal> {
        let facts = self.facts();
        let column = moving.column;
        self.done(&call, "moved", column, Say::Whole, move |list, _, seed| {
            Ok(commands::move_column(list, moving, whole, &facts, seed)?)
        })
        .await
    }

    async fn move_workspace(&self, call: Call, moving: MoveWorkspace) -> Result<Done, Refusal> {
        let MoveWorkspace { workspace, index } = moving;
        self.done(&call, "moved", workspace, Say::Whole, move |list, _, _| {
            Ok(model::move_workspace(list, workspace, index)?)
        })
        .await
    }

    async fn size(&self, call: Call, size: Size) -> Result<Done, Refusal> {
        let Size { column, width } = size;
        self.done(&call, "sized", column, Say::Whole, move |list, _, _| {
            Ok(model::size(list, column, width)?)
        })
        .await
    }

    async fn height(&self, call: Call, height: Height) -> Result<Done, Refusal> {
        let Height { pane, height } = height;
        self.done(&call, "heightened", pane, Say::Whole, move |list, _, _| {
            Ok(model::height(list, pane, height)?)
        })
        .await
    }

    async fn even(&self, call: Call, one: OneColumn) -> Result<Done, Refusal> {
        let column = one.column;
        self.done(&call, "evened", column, Say::Whole, move |list, _, _| {
            Ok(model::even(list, column)?)
        })
        .await
    }

    async fn maximize(&self, call: Call, maximize: Maximize) -> Result<Done, Refusal> {
        let Maximize { column, full } = maximize;
        self.done(&call, "maximized", column, Say::Whole, move |list, _, _| {
            Ok(model::maximize(list, column, full)?)
        })
        .await
    }

    async fn display(&self, call: Call, show: ShowAs) -> Result<Done, Refusal> {
        let ShowAs { column, display } = show;
        self.done(&call, "displayed", column, Say::Whole, move |list, _, _| {
            Ok(model::display(list, column, display)?)
        })
        .await
    }

    async fn group(&self, call: Call, one: OneColumn) -> Result<Done, Refusal> {
        let column = one.column;
        self.done(
            &call,
            "grouped",
            column,
            Say::Whole,
            move |list, _, seed| Ok(model::group(list, column, seed)?),
        )
        .await
    }

    async fn regroup(&self, call: Call, regroup: Regroup) -> Result<Done, Refusal> {
        let Regroup { column, toward } = regroup;
        self.done(&call, "regrouped", column, Say::Whole, move |list, _, _| {
            Ok(model::regroup(list, column, toward)?)
        })
        .await
    }

    async fn move_group(&self, call: Call, moving: MoveColumn) -> Result<Done, Refusal> {
        self.moving(call, moving, true).await
    }

    async fn fill(&self, call: Call, fill: Fill) -> Result<Done, Refusal> {
        let Fill { column, fill } = fill;
        self.done(&call, "filled", column, Say::Whole, move |list, _, _| {
            Ok(model::fill(list, column, fill)?)
        })
        .await
    }

    async fn tidy(&self, call: Call, tidy: Tidy) -> Result<Done, Refusal> {
        self.change(&call, "tidied", None, Say::Whole, move |list, _, _| {
            model::tidy(list, tidy.keep, &tidy.projects);
            Ok(())
        })
        .await
        .map(|()| Done {})
    }

    async fn arrange(&self, call: Call, arrange: Arrange) -> Result<Done, Refusal> {
        let leads = (arrange.leads).unwrap_or_else(|| self.grouped.iter().cloned().collect());
        let whose = self.whose(&call);
        self.change(
            &call,
            "arranged",
            None,
            Say::Whole,
            move |list, tx, seed| {
                let before = list.clone();
                model::arrange(list, &arrange.projects, arrange.only, &leads, seed);
                // Undo puts back the Person's Arrange of every Project, and
                // none past one that moved nothing. One with `only`, as a
                // Thread made a Project's, is another change.
                if arrange.only.is_some() {
                    return Ok(());
                }
                let after = list.clone();
                let last = (after != before).then_some(LastArrange { before, after });
                keep_arranged(tx, whose, last.as_ref())
            },
        )
        .await
        .map(|()| Done {})
    }

    async fn follow(&self, call: Call, mut follow: Follow) -> Result<Done, Refusal> {
        let facts = self.facts();
        if follow.leads.is_none() {
            follow.leads = Some(self.grouped.iter().cloned().collect());
        }
        let folders = self.folders();
        self.change(&call, "moved", None, Say::Whole, move |list, _, seed| {
            for moved in &mut follow.panes {
                if let Some(args) = &mut moved.args {
                    folder::of_pane(&folders, list, moved.pane, args)?;
                }
            }
            commands::follow(list, follow, &facts, seed)?;
            Ok(())
        })
        .await
        .map(|()| Done {})
    }

    async fn unarrange(&self, call: Call, _: Nothing) -> Result<Done, Refusal> {
        let whose = self.whose(&call);
        let how = move |list: &mut Arrangement, tx: &mut Tx<'_>, _: &Seed| {
            let Some(last) = load_arranged(tx.sql(), whose)? else {
                return Err(Refusal::conflict("There is no Arrange to undo.").into());
            };
            model::unarrange(list, last.before, &last.after)?;
            keep_arranged(tx, whose, None)
        };
        self.change(&call, "unarranged", None, Say::Whole, how)
            .await
            .map(|()| Done {})
    }

    async fn take(&self, call: Call, take: Take) -> Result<Done, Refusal> {
        let row = self.whose(&call).row();
        self.change(&call, "taken", None, Say::Whole, move |list, tx, seed| {
            let taken: bool = tx.sql().query_row(
                "SELECT taken FROM workspaces_arrangements WHERE device = ?1",
                [&row],
                |row| row.get(0),
            )?;
            if taken {
                return Err(Refusal::conflict(
                    "The engine took a window's workspaces already: it takes them once.",
                )
                .into());
            }
            tx.sql().execute(
                "UPDATE workspaces_arrangements SET taken = 1 WHERE device = ?1",
                [&row],
            )?;
            Ok(model::take(list, take.workspaces, seed)?)
        })
        .await
        .map(|()| Done {})
    }
}

/// A Pane an Agent opened, and what it opens by (`Workspaces::for_agent`).
struct ForAgent {
    shows: Shown,
    /// What this machine places by, read before the change.
    facts: Facts,
    /// Its kind opens as a Group of its own.
    grouped: bool,
    /// Its Project is of no Project.
    scratch: bool,
    /// The Thread its Agent's pass was made for.
    thread: Option<Uuid>,
    by: AgentId,
}

impl ForAgent {
    /// The Pane of `list` that shows it already, if one does.
    fn shown(&self, list: &Arrangement) -> Option<PaneId> {
        model::showing_asked(list, &self.facts.leads, &self.shows).map(|shown| shown.id)
    }

    /// Opens it at `place`, or where the Flow says with none: one shown
    /// already stays where it is. A new one takes the ID `id`, the one
    /// another arrangement shows it under, so a Pane has one ID on every
    /// device; with none, or where `list` holds that ID for another
    /// Pane, the seed's. The Pane, and whether it is a new one.
    fn open(
        &self,
        list: &mut Arrangement,
        place: Option<Place>,
        id: Option<PaneId>,
        seed: &Seed,
    ) -> Result<(PaneId, bool), Refusal> {
        let ForAgent {
            shows,
            facts,
            grouped,
            scratch,
            thread,
            by,
        } = self;
        let (grouped, scratch, thread) = (*grouped, *scratch, *thread);
        if let Some(shown) = self.shown(list) {
            return Ok((shown, false));
        }
        // A kind that opens as a Group of its own does so here too, unless
        // it goes into another Pane's column, which stays as it is.
        let stacks = matches!(
            place,
            Some(Place::Beside {
                side: Side::Above | Side::Below,
                ..
            })
        );
        // What its Agent opens with no place goes where the Flow says: into
        // the Group of the Thread its pass was made for (ADR 0065, decisions
        // 6 and 7), else on its Project's workspace (ADR 0102, decision 4).
        let asked = Asked {
            flow: facts.flow,
            project: shows.project,
            grouped,
            home: facts.at_home(&shows.kind),
            opens: facts.opens(&shows.kind),
            when: facts.when(&shows.kind),
            scratch,
            from: None,
            on: None,
            by: By::Agent { thread },
        };
        let place = place.or_else(|| placing::place(list, &facts.leads, asked));
        let opening = Opening {
            place,
            // Its new column is as wide as its kind's rule says.
            width: facts.width(&shows.kind),
            by: Some(*by),
            id: id.filter(|id| model::panes(list).all(|pane| pane.id != *id)),
            ..Opening::of(shows.clone())
        };
        let pane = model::open(list, opening, seed)?;
        if grouped && !stacks {
            model::group_pane(list, pane, seed)?;
        }
        Ok((pane, true))
    }
}

impl Workspaces {
    async fn panes(&self, call: Call, _: Nothing) -> Result<Vec<SeenWorkspace>, Refusal> {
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

    async fn open_pane(&self, call: Call, open: OpenPane) -> Result<Opened, Refusal> {
        let (wall, me) = walled(&call)?;
        let mut args = open.args;
        let kind = self.an_agents(&open.kind, &args)?;
        in_its_project(&call, kind, &mut args).await?;
        in_its_copy(&call, kind, &mut args);
        from_its_copy(&call, kind, &mut args).await;
        let shows = Shown {
            project: wall.project,
            kind: open.kind,
            args,
        };
        // Said in the machine's log, for the windows of other machines
        // that show the Agent's Thread: each places it in its own
        // arrangement (ADR 0120, decision 6). A pass that names no Thread
        // has no Group there to go into.
        let said = call.thread().map(|thread| PaneAsked {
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
        let thread = call.thread();
        let opening = (self.for_agent(&call, shows, thread, me, None)).await;
        let changing = Changing::of(&call, "opened", None, Say::Whole)?;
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
                let project = opening.shows.project;
                let shows = |list: &Arrangement| {
                    let place =
                        |thread| placing::agents_place(list, &opening.facts.leads, project, thread);
                    thread.and_then(place).is_some()
                };
                let all: Vec<_> = (all.into_iter().enumerate())
                    .filter(|(at, (_, list))| *at == 0 || shows(list))
                    .map(|(_, one)| one)
                    .collect();
                if let Some(said) = &said {
                    let thread = said.thread.to_string();
                    tx.emit("pane.asked", VERSION, Some(&thread), author, said)?;
                }
                // One shown already in an arrangement keeps its ID in each
                // it is new in: the first's, this machine's own window's
                // before another device's.
                let id = all.iter().find_map(|(_, list)| opening.shown(list));
                let mut opened = changing.each(tx, &all, |list, seed| {
                    let place = beside.and_then(|beside| beside.place(list, wall).ok());
                    opening.open(list, place, id, seed)
                })?;
                // The caller's own answers: another device's that refuses
                // keeps its own as it was.
                Ok(opened.swap_remove(0)?)
            })
            .await?;
        Ok(Opened { pane, new })
    }

    async fn place_asked(&self, call: Call, asked: PlaceAsked) -> Result<Placed, Refusal> {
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
            .change(&call, "opened", None, Say::Whole, move |list, tx, seed| {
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
                if placing::agents_place(list, &opening.facts.leads, project, thread).is_none() {
                    return Ok((None, false));
                }
                let (pane, new) = opening.open(list, None, None, seed)?;
                Ok((Some(pane), new))
            })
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
        ForAgent {
            facts: self.facts(),
            grouped: self.grouped.contains(&shows.kind),
            scratch: known.or(scratch) == Some(true),
            shows,
            thread,
            by,
        }
    }

    async fn move_own(&self, call: Call, moving: MoveOwn) -> Result<Done, Refusal> {
        let MoveOwn { pane, beside } = moving;
        let wall = walled(&call)?.0;
        let facts = self.facts();
        self.its_own(&call, "moved", pane, move |list, seed| {
            let moving = MovePane {
                pane,
                place: beside.place(list, wall)?,
                grouped: None,
            };
            commands::move_pane(list, moving, &facts, seed)
        })
        .await
    }

    async fn close_own(&self, call: Call, one: OnePane) -> Result<Done, Refusal> {
        let pane = one.pane;
        let facts = self.facts();
        self.its_own(&call, "closed", pane, move |list, seed| {
            commands::close(list, pane, &facts, seed)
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
        kind: &'static str,
        pane: PaneId,
        mut how: impl FnMut(&mut Arrangement, &Seed) -> Result<(), Refusal> + Send + 'static,
    ) -> Result<Done, Refusal> {
        let (wall, me) = walled(call)?;
        let changing = Changing::of(call, kind, Some(pane.to_string()), Say::Whole)?;
        let whose = self.whose(call);
        call.command(move |tx| {
            let all = all_begun(tx, whose)?;
            let shown = anywhere(&all, wall, pane).unwrap_or(0);
            let mut did = changing.each(tx, &all, |list, seed| {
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

pub use stood::{LEFT, SHOWN};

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

/// How a change's event says it.
#[derive(Clone, Copy)]
enum Say {
    /// The whole arrangement after it.
    Whole,
    /// Only this Pane's new args.
    Args(PaneId),
    /// Only what this Pane said it shows.
    Named(PaneId),
    /// The whole arrangement after it, and what is set aside now.
    Aside,
}

/// Whose arrangement it is: a device's, or with none this machine's own
/// window's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Whose(Option<DeviceId>);

impl Whose {
    /// This machine's own window's.
    const HERE: Whose = Whose(None);

    /// What its row is kept under.
    fn row(self) -> String {
        self.0
            .map_or_else(|| "here".to_owned(), |device| device.to_string())
    }

    /// Whose arrangement the row kept under `row` is; none for a key that
    /// is no device's.
    fn of_row(row: &str) -> Option<Whose> {
        if row == "here" {
            return Some(Whose::HERE);
        }
        row.parse().ok().map(|device| Whose(Some(device)))
    }
}

impl Workspaces {
    /// A change about one thing, which answers nothing of its own.
    async fn done(
        &self,
        call: &Call,
        kind: &'static str,
        subject: impl ToString,
        say: Say,
        how: impl FnOnce(&mut Arrangement, &mut Tx<'_>, &Seed) -> Result<(), Error> + Send + 'static,
    ) -> Result<Done, Refusal> {
        let subject = Some(subject.to_string());
        self.change(call, kind, subject, say, how).await?;
        Ok(Done {})
    }

    /// Runs a command on its caller's arrangement, and keeps and says it
    /// when it changed; one no change touched says nothing of it, so the
    /// kernel answers it with no place in the log, unless `how` said a
    /// fact of its own, as `open_pane` says that its Agent asked. What it
    /// makes takes IDs derived from its command's ID, and one whose IDs
    /// the arrangement holds already ran.
    async fn change<T>(
        &self,
        call: &Call,
        kind: &'static str,
        subject: Option<String>,
        say: Say,
        how: impl FnOnce(&mut Arrangement, &mut Tx<'_>, &Seed) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Refusal>
    where
        T: Serialize + DeserializeOwned + Send + 'static,
    {
        let changing = Changing::of(call, kind, subject, say)?;
        let whose = self.whose(call);
        call.command(move |tx| {
            let before = begun(tx, whose)?;
            changing.seed.unused(&before)?;
            let aside = load_aside(tx.sql(), whose)?;
            let mut list = before.clone();
            let answer = how(&mut list, tx, &changing.seed)?;
            changing.keep(tx, whose, (&before, &aside), list)?;
            Ok(answer)
        })
        .await
    }
}

/// One command's change of the arrangements: how each that changed is
/// said, and what the command makes by.
struct Changing {
    kind: &'static str,
    subject: Option<String>,
    say: Say,
    author: Participant,
    seed: Seed,
}

impl Changing {
    fn of(
        call: &Call,
        kind: &'static str,
        subject: Option<String>,
        say: Say,
    ) -> Result<Changing, Refusal> {
        Ok(Changing {
            kind,
            subject,
            say,
            author: call.participant(),
            seed: Seed::of(&call.command_id()?.to_string()),
        })
    }

    /// Keeps `list` as the arrangement of `whose` and says it, when it is
    /// not as it stood `before`.
    fn keep(
        &self,
        tx: &mut Tx<'_>,
        whose: Whose,
        (before, aside): (&Arrangement, &Arrangement),
        list: Arrangement,
    ) -> Result<(), Error> {
        if list == *before {
            return Ok(());
        }
        tx.sql().execute(
            "UPDATE workspaces_arrangements SET workspaces = ?2 WHERE device = ?1",
            [whose.row(), serde_json::to_string(&list)?],
        )?;
        // Where each Pane stands after the change, said before it, so the
        // change is the last event its command is answered at (P1-8).
        let aside_now = load_aside(tx.sql(), whose)?;
        stood::say(
            tx,
            whose.0,
            self.author,
            [before, aside],
            [&list, &aside_now],
        )?;
        let change = match self.say {
            Say::Args(pane) => Change::Args {
                pane,
                args: model::args_of(&list, pane).cloned().unwrap_or_default(),
            },
            Say::Named(pane) => Change::Named {
                pane,
                named: model::named_of(&list, pane).cloned(),
            },
            Say::Whole => Change::Whole { workspaces: list },
            Say::Aside => Change::Aside {
                aside: Aside::of(&aside_now),
                workspaces: list,
            },
        };
        let said = Changed {
            change,
            device: whose.0,
        };
        let subject = self.subject.as_deref();
        tx.emit(self.kind, VERSION, subject, self.author, &said)?;
        Ok(())
    }

    /// Runs the command on each of `all` in turn, inside its one change,
    /// and keeps and says each arrangement it changed, with an event of
    /// its own that names its device. One `how` refuses, or whose IDs the
    /// command made already, stays as it was: each answers for itself,
    /// in the order of `all`.
    fn each<T>(
        &self,
        tx: &mut Tx<'_>,
        all: &[(Whose, Arrangement)],
        mut how: impl FnMut(&mut Arrangement, &Seed) -> Result<T, Refusal>,
    ) -> Result<Vec<Result<T, Refusal>>, Error> {
        let mut answers = Vec::with_capacity(all.len());
        for (whose, before) in all {
            let mut list = before.clone();
            let unused = self.seed.unused(before);
            let answer = unused.and_then(|()| how(&mut list, &self.seed));
            if answer.is_ok() {
                let aside = load_aside(tx.sql(), *whose)?;
                self.keep(tx, *whose, (before, &aside), list)?;
            }
            answers.push(answer);
        }
        Ok(answers)
    }
}

/// The arrangement of `whose` as a command finds it. A device's first
/// command here makes its row, for what is kept beside the arrangement.
fn begun(tx: &mut Tx<'_>, whose: Whose) -> Result<Arrangement, Error> {
    let before = load(tx.sql(), whose)?;
    tx.sql().execute(
        "INSERT OR IGNORE INTO workspaces_arrangements (device, workspaces)
         VALUES (?1, ?2)",
        [whose.row(), serde_json::to_string(&before)?],
    )?;
    Ok(before)
}

/// As `all`, for a command: the row of `whose` is made.
fn all_begun(tx: &mut Tx<'_>, whose: Whose) -> Result<Vec<(Whose, Arrangement)>, Error> {
    begun(tx, whose)?;
    all(tx.sql(), whose)
}

/// Every arrangement this engine keeps: the one of `whose` first, then
/// each other one that has a row, by its key. Another's that cannot be
/// read is left out, so it keeps no command from the rest.
fn all(sql: &rusqlite::Connection, whose: Whose) -> Result<Vec<(Whose, Arrangement)>, Error> {
    let mut all = vec![(whose, load(sql, whose)?)];
    let mut rows = sql.prepare(
        "SELECT device, workspaces FROM workspaces_arrangements WHERE device != ?1
         ORDER BY device",
    )?;
    let rows = rows.query_map([whose.row()], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (device, text) = row?;
        if let (Some(other), Ok(list)) = (Whose::of_row(&device), parsed(&text)) {
            all.push((other, list));
        }
    }
    Ok(all)
}

/// The first of `all` that shows `pane` to a caller behind `wall`;
/// refused when none does.
fn anywhere(all: &[(Whose, Arrangement)], wall: Wall, pane: PaneId) -> Result<usize, Refusal> {
    (all.iter())
        .position(|(_, list)| seen(list, wall, pane).is_ok())
        .ok_or_else(no_such_pane)
}

/// The arrangement of `whose`. A device that changed nothing here yet has
/// one empty workspace, whose ID is derived from the device's, so it holds
/// from the first read with nothing written.
fn load(sql: &rusqlite::Connection, whose: Whose) -> Result<Arrangement, Error> {
    let text: Option<String> = (sql)
        .query_row(
            "SELECT workspaces FROM workspaces_arrangements WHERE device = ?1",
            [whose.row()],
            |row| row.get(0),
        )
        .optional()?;
    match text {
        Some(text) => parsed(&text),
        None => Ok(model::start_from(&Seed::of(&whose.row()))),
    }
}

/// The last Arrange by Project, while Undo may put it back: the
/// arrangement before it, and after it (ADR 0102, decision 9).
#[derive(Serialize)]
struct LastArrange {
    before: Arrangement,
    after: Arrangement,
}

/// The last Arrange by Project, if there is one to undo.
fn load_arranged(sql: &rusqlite::Connection, whose: Whose) -> Result<Option<LastArrange>, Error> {
    let Some(text) = kept_in(sql, whose, "arranged")? else {
        return Ok(None);
    };
    let mut kept: serde_json::Value = serde_json::from_str(&text)?;
    Ok(Some(LastArrange {
        before: read(kept["before"].take())?,
        after: read(kept["after"].take())?,
    }))
}

/// Keeps `last` as the last Arrange by Project; none, when there is none
/// to undo.
fn keep_arranged(tx: &Tx<'_>, whose: Whose, last: Option<&LastArrange>) -> Result<(), Error> {
    let kept = last.map(serde_json::to_string).transpose()?;
    tx.sql().execute(
        "UPDATE workspaces_arrangements SET arranged = ?2 WHERE device = ?1",
        [Some(whose.row()), kept],
    )?;
    Ok(())
}

/// The workspaces set aside; none when there are none.
fn load_aside(sql: &rusqlite::Connection, whose: Whose) -> Result<Arrangement, Error> {
    let text = kept_in(sql, whose, "aside")?;
    Ok(text.as_deref().map(parsed).transpose()?.unwrap_or_default())
}

/// Keeps `aside` as the workspaces set aside; none, when it is empty.
fn keep_aside(tx: &Tx<'_>, whose: Whose, aside: &[model::Workspace]) -> Result<(), Error> {
    let kept = (!aside.is_empty())
        .then(|| serde_json::to_string(aside))
        .transpose()?;
    tx.sql().execute(
        "UPDATE workspaces_arrangements SET aside = ?2 WHERE device = ?1",
        [Some(whose.row()), kept],
    )?;
    Ok(())
}

/// What `whose` row keeps beside its arrangement in `column`, `aside` or
/// `arranged`; none for a device with no row yet.
fn kept_in(
    sql: &rusqlite::Connection,
    whose: Whose,
    column: &str,
) -> Result<Option<String>, Error> {
    let kept: Option<Option<String>> = (sql)
        .query_row(
            &format!("SELECT {column} FROM workspaces_arrangements WHERE device = ?1"),
            [whose.row()],
            |row| row.get(0),
        )
        .optional()?;
    Ok(kept.flatten())
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::ProjectId;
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
