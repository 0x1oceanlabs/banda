# Workspaces

`platform/workspaces`, a part of the platform. How this machine's Panes are
arranged: workspaces one under another, each a Strip of columns. The
arrangement is each device's (ADR 0127, decision 3): the engine keeps one
for each device that comes in at its door, a call reads and writes its
caller's, and a change's event names its device, so a window follows its
own. An Agent under its pass reaches this machine's own window's; the
CLI (`banda`) reaches the one of the device where its Person is, their
window touched last (`Call::person_at`, #4637), and this machine's own
window's where none is open. A device new to the
engine starts with one empty workspace, and a device removed takes its
arrangement with it: the part hears the devices say `removed`. One the
network knows by another ID now (`id_changed`) has its arrangement under
that one from then on, with what it placed there a moment before below
it. A failed write keeps later device changes behind it until the
Listener can commit the arrangement and its place together (#4012).
A session still in by the ID before
changes nothing more here (`workspaces_was`): the device comes in again
by its own. What an
Agent opens is placed in each arrangement that shows its Task, under one
ID, the one it has where a device shows it already: its tools open, move
and close the Pane in every one that has it, and list them together.

The main Window holds `workspaces.cards` for its device (#5010). While
any page on that device holds it, left or right of the Agent's own Task
opens a tab in its Group, as leaving out the place does. This applies to
new Panes other than Tasks. Older clients without the stream still use columns. Closing the
last stream ends the rule for future opens, leaving existing Panes in
place (`engine/src/opening.rs`, ADR 0065 §7).

The Tiling's `window.json` lists all arrangement commands. The card's
actions declare their keys there. The others have `formerKeys` so the
look can read older bindings. Where the card kept a key, `keysTo`
names its owner (#5050).

Where each Pane stands is said in the machine's log for any part that
lets go of what a Pane shows (P1-8): `pane.shown` {device, pane, project,
kind, args} as a Pane comes into a device's arrangement, shown or set
aside, or its kind or args change, and `pane.left` with what it showed
last as it goes from it: closed, its arrangement reset, its device
removed. A device known by another ID has its Panes shown there first,
then left here, so what they show always has one. A move keeps the Pane, and says neither. One that shows another
Project's now, as beside a Task that moved, says both: `pane.shown` of
the Project it came to, then `pane.left` of the one it was of. The
terminal hears them, and the browser's tabs. One who only reads the
machine is told of it the facts of their own device's arrangement and
`pane.asked` (`app.toml`, `[readers]`). Every fact the part writes, a change of an
arrangement by its command's name, `came` as a device's arrangement goes
to its new ID, `pane.shown`, `pane.left` and `pane.asked`, is declared once, as `Fact` in `engine/src/fact.rs`: the
contract's `workspaces/Fact.ts` is written from it.

A Pane of another machine's Project is that machine's to hear too (ADR
0182): each word is carried there in the outbox (`stood.carry`, in order
per Pane and Project, kept 7 days while that machine is away, and held
until it is updated where its Banda knows no `stood` yet: ADR 0183,
decision 5) as `stood`, the one method a machine says by its own key,
marked `FromMachines` and refused to any other caller. There it is said
again in that machine's own log, its `device` named under the sending
machine, so a shell drawn on two machines stops once neither draws it.
The Panes another machine said stand here are kept (`workspaces_theirs`),
and each is said to have left as that machine is removed from the
network, on any machine of it: it says nothing itself any more.

What a Pane is called is its own, beside its kind and args (ADR 0143,
decision 5): a window tells the engine what its Pane says it shows now
(`name_pane`: a title and a quieter detail, as a terminal's program and
folder, and what closing it ends, as the program that terminal runs,
which a window just drawing the Pane asks about before the Pane said it
there, #4311), once that has stood for a second
(`client/web/src/tiling/naming.ts`), so every client calls it the same,
a Pane no window draws now too. One that said none is named by its
kind. Its icon is its kind's still, which only the page knows. An
Agent's `panes` says no name: what an Agent sees of a Pane is its kind's
to say (`AgentPane`), and a terminal's name is what its Person runs.

What a Group closed last comes back (`reopen`, by the Group;
`platform/tiling/src/closed.rs`): the
arrangement keeps it, one for each Group (`Workspace.closed`: what the
Pane showed, what it was called and the Agent that opened it), so it is
the engine's alone, lives as long as the workspaces do, and every client
hears it with the arrangement. `close` and an Agent's `close_pane` keep
it, in place of what the Group kept before; a Pane in no Group keeps
nothing. A Task's own Pane is not kept, which its list brings back, nor
one of a kind whose close ends what it shows, as a terminal's ends its
program (`PaneKind.gone`, which the engine reads from its App's
`window.json` as it reads `narrow`): their close leaves what was kept.
It comes back as a new Pane, as `pane.left` was said of the old one, in
the Group's column right of its first, by the name it had. It is
forgotten once brought back, once a Pane shows the same again, with its
Group, and for the Project a Task left as its Group follows it.

Where two arrangements join (`platform/tiling/src/model/join.rs`: by
`bring_back`, by `take` of a window's own, as a device is known by
another's ID), the first keeps what both show. A Task is there once, by its Thread. Any
other Pane repeats one its Task has in sight, in its Group or in none, so
a Diff beside two Tasks stays beside both. Where two Groups of a Task
become one, the Person's Pane of each is one by the args its kind calls
its own (`PaneKind.own`, from `window.json`), as a Diff by its folder
whatever its scope. One an Agent opened is a second tab beside theirs, and
two the Person opened in one Group were meant: those go only where both
show the very same. What stood beside a Task that is open already goes
into the Group that one is in, with what that Group closed last; where
the Person took the Task out of its Group, those Panes stay in none.

## Where things are

- **`engine/`**, its part in the engine. The head of `engine/src/lib.rs`
  says what it does and why, and its `methods!` table there is its contract;
  `arrange.rs` holds the Person's arrangement commands, `agent.rs` an
  Agent's Pane operations and wall rules, and `store.rs` keeping each
  device's arrangement in SQLite and emitting its change facts.
- **The Tiling's model** is a crate of its own beside this part,
  [`platform/tiling`](../tiling/src/lib.rs) (`banda-tiling`): the
  arrangement and its rules (`model.rs`), where a Pane with no place goes
  (`placing.rs`), the commands as functions of the arrangement
  (`commands.rs`), what a Group closed last and how it comes back
  (`closed.rs`), the words of `tiling.toml` they read (`rule.rs`,
  `columns.rs`), and what a device looks at with what a change does to
  it (`view.rs`: the focus, the screen, where the focus goes back to
  after a close, and the side of a Group that fills the card
  while the focus stays in it; ADR 0135, decisions 7 and 9; ADR 0188).
  A side is the Group's first column, or all the columns after it (the
  side panel's one or two tiles; #2742, row 39): a side whole stays so as
  the focus goes between its columns and as one of them closes, and the
  focus on the other side gives it back. For this rule (`whole_in`),
  a Thread shown as a tab counts as focus on its host's panel. Only
  the focus on screen can give a side back (#4919).
  The upper tile's column keeps the share of the panel's height the
  Person gave it (`Column.height`, by `tile_height`, #4201). Without a
  saved share the two tiles split the height equally.
  It is a leaf, with no store, file or clock, so it also
  builds for a client as WebAssembly (`cargo build -p banda-tiling
  --target wasm32-unknown-unknown`; ADR 0088, decision 11), and its
  `tests/leaf.rs` holds it one. The engine's part keeps the arrangement
  and calls it. Its `tests/traces.rs` records the golden traces in
  `traces/` here. The window loads the model as one WebAssembly file,
  [`platform/tiling/wasm`](../tiling/wasm/src/lib.rs)
  (`banda-tiling-wasm`): a command as JSON in, its answer as JSON out. The
  window's build makes the file (`tilingModel` in
  `client/web/vite.config.ts`), the window draws ahead of the engine by
  it (`client/web/src/tiling/engine.ts`), and its `parity.test.ts`
  replays the traces through it.
- **What an Agent may open** is each App's own to say: its engine part's
  `AGENT_PANES`, a kind with the rule its args keep, what an Agent sees of
  it and the folder it shows (`AgentPane` in
  `platform/tiling/src/agent.rs`). The engine hands them over as it
  starts (`agent_panes` in `engine/src/apps.rs`), so this part names no
  App for them: its Project's Threads, the Diff, a file and Files on a
  folder of its Project. The browser's is there for what an Agent sees
  of one, and opens none: a page opens with `browser_open` (ADR 0132,
  slice 4). An App's screen
  (`apps.view`) is the platform's own. A new kind is a line in its App,
  and one in that list. `open_pane` is its one door, and `banda files` in
  an Agent's shell goes through it (ADR 0134, decision 4):
  `workspaces.open` is refused an Agent's pass. A kind that takes the Copy
  its Agent's session works in says so (`AgentPane.takes_copy`: the
  Diff, a terminal, Files): opened from such a session, its arg `copy`
  names that Copy and no other, as the call's pass does
  (`Call::works_in`; ADR 0145, decision 10), whatever its Agent gave
  there. Placed for another machine's Agent (`place_asked`), its kind's
  rule is asked of its args without that `copy`. A Harness's shells
  name the Copy they run in on their calls, so `banda files` there opens
  in it too. A kind that shows a file by its path says which arg
  (`AgentPane.file`: `files.file`'s `path`): a relative one is written
  whole from the folder its Agent's session works in, the Project's or a
  Copy's, joined and not held there, as no Project holds a file's path;
  of no Project it stays as given, as that folder moves once the Task is
  made a Project.
  An Agent's ask is told the Pane that shows it already in its Task's
  Group, whoever opened it, and changes nothing there; a file's at
  another line than it asks for is not it. Out of that Group it is told
  the one it opened itself, one in the Group it asks to open in, and
  one in no Group: another Task's, which its Person would not see, is
  not it. Where its Task does not stand, any that shows the
  same is it. What it is told is the Pane of an arrangement that shows
  its Task, this machine's own window's first. A kind that
  shows a folder (`AgentPane.folder`: Files' `dir`), opened or changed
  with none named, shows its Project's own (`""`), whoever called: the
  page is never handed a Pane it cannot draw (#3203).
- Its settings: `~/.config/banda/tiling.toml`.
- **`app.toml`**, what no code says ([how a module declares
  itself](../../apps/README.md)).

## Its decisions

[The index](../../docs/adr/README.md) says which of them still bind.

- [ADR 0005](../../docs/adr/0005-a-hackable-tiling-workspace.md): A hackable tiling workspace: one list of actions, calm tiles, modules on an open contract
- [ADR 0019](../../docs/adr/0019-an-agent-works-with-threads-as-a-person-does.md): An Agent works with Threads as a Person does
- [ADR 0025](../../docs/adr/0025-the-workspaces-live-in-the-engine-and-the-mouse-works-them-as-niris.md): The workspaces live in the engine, and the mouse works them as niri's
- [ADR 0029](../../docs/adr/0029-an-agent-drives-a-tab-with-banda-s-own-tools-beside-its-thread.md): An Agent drives a tab with Banda's own tools, beside its Thread
- [ADR 0032](../../docs/adr/0032-an-agent-sees-other-spaces-panes-when-its-person-lets-it.md): An Agent sees other Spaces' Panes when its Person lets it
- [ADR 0039](../../docs/adr/0039-banda-keeps-its-problems-and-shares-them-only-when-asked.md): Banda keeps its problems, and shares them only when asked
- [ADR 0065](../../docs/adr/0065-columns-group-the-deck-moves-to-alt-t-and-an-agents-panes-are-its-group.md): Columns group, the Deck moves to Alt+T, and an Agent's Panes are its Group
- [ADR 0083](../../docs/adr/0083-banda-keeps-its-own-state-out-of-an-agents-reach-and-only-the-persons-gesture-acts-as-the-person.md): Banda keeps its own state out of an Agent's reach, and only the Person's gesture acts as the Person
- [ADR 0087](../../docs/adr/0087-the-window-holds-the-areas-the-tiling-the-panes-and-here-is-their-context.md): The Window holds the areas, the Tiling the Panes, Apps fill them, and Here is their context
- [ADR 0088](../../docs/adr/0088-motion-runs-on-the-compositor-and-content-takes-its-size-once.md): Motion runs on the compositor, and content takes its size once
- [ADR 0101](../../docs/adr/0101-machines-are-peers-and-there-is-no-home-host.md): Machines are peers, and there is no home host
- [ADR 0102](../../docs/adr/0102-in-the-row-and-solo-a-project-has-its-own-workspace-and-free-workspaces-hold-the-rest.md): In the row and solo, a Project has its own workspace, and free workspaces hold the rest
- [ADR 0110](../../docs/adr/0110-where-a-pane-opens-is-one-rule-in-the-workspaces-module.md): Where a Pane opens is one rule, in the `workspaces` module
- [ADR 0120](../../docs/adr/0120-what-stage-2-left-for-another-machine-goes-by-the-roads-it-built.md): What stage 2 left for another machine goes by the roads it built
- [ADR 0127](../../docs/adr/0127-the-window-shows-and-asks-and-each-thing-has-one-place.md): The window shows and asks, and each thing has one place

[The architecture](../../docs/architecture.md#modules) is the map this page
is one part of. A change to this part changes this page in the same PR.
