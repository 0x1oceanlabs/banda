# Apps

An App is one folder here, a part of the platform one folder in
`platform/`, and both declare themselves the same way. This page says
how. Each App's own page is its folder's `README.md`.
[The architecture](../docs/architecture.md#modules) is the map this page
is one part of. A change to how a module declares itself changes this
page in the same PR.

## How a module declares itself

A module declares itself in its code and a short `app.toml` (ADR 0022,
which calls it `module.toml`).
Its engine part is the `Module` it gives the kernel, with its `methods!`
table. Its window part is one
`defineModule({ id, engine, panes, watches, actions, sources, bar, slots, previewers, items, start })`
exported from its Pane package; the window lists these in
`client/web/src/modules.ts`, the one place that names a module, and builds its
registries from them. `start` runs once with the window API, for a module
that acts on the window when the desktop tells it something.
`slots` are what it puts in other Apps' things, each a Slot by its name
(ADR 0082, decision 8; `@banda/ui/slots`): Git's rows in Threads'
`thread.details`, a Thread's details card (ADR 0034), and Threads' Mark of
a Thread in the Tiling's `pane.header`, a Pane's header and its tile's
label in the Overview (ADR 0062, decision 17), and how it stands at the
end of its head in the new window's card (`at: "end"`), where the window
names another machine too. The window gives what the modules that run put in
each (`Slots`), and each Slot's owner reads its own in one place
(`useSlot`), in the modules' order. A Pane's header gives what fills it
the Pane alone: Threads finds the Thread it shows among what the Apps
list, which the window gives them (`useItem`, #943). A Pane puts
its own buttons in the header the frame draws with `InHeader`. Threads'
own action `agents.task.details{part}` shows the focused Thread's card
with a part of its rows open, as git's Alt+Shift+G runs it for its branch
picker.
`items` are its item actions (ADR 0087, decision 12): what the Person
does to one of the Items it lists, as renaming or putting a Thread off. Each
is an action, by a key too, with the row it shows for an Item; the Thread
menu lists them, its App's and then the sidebar list's Archive, and the
Pane menu and the Banda menu's Tab those offered there. The window finds
an Item's App by the first word of its Pane kind, and runs each by id.
`previewers` are how it draws kinds of file (ADR 0073, decision 6): each
`definePreviewer({ id, title, match, priority, can, load })`, whose view
`load` imports only once a file of its kind is shown. The window gathers
every module's and gives them to its Panes as `@banda/ui`'s
`Previewers`; `pickPreviewer` takes the Person's pick for the extension,
else the closest match (extension, MIME, MIME family, first bytes), then
the higher priority. A view is keyed by its previewer, so the next file of
its kind updates it rather than drawing it anew.
`app.toml` holds only what no code says. Its `kind` is `app` in
`apps/` and `platform` in `platform/`; `api` is the major of the App
API it is written to, a whole number; `[needs]` stays empty until what
an App needs (ADR 0082, decision 2) is built. A platform part that writes
in the machine's log says in `[readers]` which of its facts one who only
reads the machine is told: `kinds`, the facts by their kinds, and `whose`,
the field of a fact that names the reader's own device. With no such
table, none. A part whose facts may be one Person's own says in `[own]`
which field names that Person, `whose`: such a fact is told to them alone,
but of the kinds it leaves `open`. The kernel reads both as it opens
(`kernel/src/listens.rs`). The window's own part
declares itself in `client/web/app.toml` too, with no `kind`, `api` or
`[needs]`, as it is neither an App nor a platform part (ADR 0087,
decision 1).
`banda modules` prints the three as one JSON per module
(`engine/src/modules.rs`), and the skill's `modules` topic is written
from it. The serving engine reads the window parts too: the keys in
force take their actions and scopes (ADR 0071, decision 2), and the
workspaces, as they start, the Pane kinds that open as a Group of their
own (`PaneKind.grouped`), so a Thread is a Group from its opening whoever
opens it (ADR 0065, decision 7), those that stand on their Project's
workspace (`PaneKind.home`), those that are lists (`PaneKind.narrow`),
whose new column takes the narrowest of `tiling.toml`'s widths whoever
opens it (ADR 0127, decision 4), and those whose close ends what they
show (`PaneKind.gone`), which are not kept to come back
(`workspaces.reopen`), and the args that make a Pane the one it is
(`PaneKind.own`), by which two arrangements that join show the Person no
second Diff of one folder. For those kinds, a window part it
cannot read it logs and leaves out. A path a module takes that the
contract lacks is an unstable mark in its `app.toml`, with why; the tests
hold the count at a ceiling that only falls, and `scripts/check.sh`
prints them.

**One list of Apps.** `engine/build.rs` scans the folders of `apps/` and
`platform/` with an `app.toml`, Apps first, each bucket by name. It
refuses a manifest whose id is not its folder's name, whose kind is not
its bucket's, or whose `api` or `[needs]` is wrong, and a folder with a
part's files (`engine/Cargo.toml`, `pane/` or `desktop/`'s
`package.json`, `window.json`) but no manifest. It writes the list
`engine/src/apps.rs` includes: each manifest and `window.json`, the
`SETTINGS` of the engine part's crate when the manifest names settings
files, and the engine parts `banda serve` builds, in its order, each by its builder
there (one function per App's id: a part with none fails the build, a
builder with no part fails clippy). The engine serves those and no
other, as the contract's tests check against `banda modules`. The lists
still kept by hand are held to it by the engine's tests:
`engine/Cargo.toml`'s crates and the workspace's members, and the
window's `client/web/src/modules.ts` and `client/desktop/src/modules.ts`; the tests write the contract's
`Methods` (`sdk/contract/src/generated/Methods.ts`) from it. The
settings' crate takes no App's crate: the scan writes
what each part hands it, its settings files and its window part
(`apps::HANDED`), the window parts in the window's order (`WINDOW_ORDER`
in `engine/build.rs`: a window part with no place there stops the
build). The settings' tests and the keys' read the same parts from
`platform/settings/engine/tests/whole`, with the Apps' crates as
dev-dependencies, which the engine's tests count and hold to the list.
Which of its keys only the Person changes, a part's file says itself
(`SettingsFile::only_the_person`, as `agents.toml`'s start modes), and
what a part does as the Person changes one through the engine, the
engine gives the settings module (`SettingsModule::tells`, as the agents' part
keeps the mode they chose).

## A module's contract

**Its contract** is everything it shows outward:

- **Methods it accepts**, each a call, a command or a stream with typed
  params and answer: one line in its `methods!` table, which makes the
  right, the dispatch and the module's methods as TypeScript, so the
  window's `engine.call`, `engine.command` and `engine.stream` take only
  those (ADR 0014). Each is a read or an act (ADR 0106, law 4): a command
  acts; a call or a stream reads when its right is Read, or when its line
  ends `, read`, as `terminal.watch` does, and acts otherwise. The tests
  write which each is to `sdk/contract/src/generated/does.ts`, and the
  window's client fails an act at once while its machine is away, or
  while that machine's engine answers nothing (ADR 0082, decision 11).
- **Events it publishes.** These are its published language, and they carry a
  version.
- **Its tables.** Only this module writes them, and no other module reads
  them: the kernel refuses any table outside its prefix (Tables by
  prefix, above).
- **Tools** it offers Agents: a `methods!` line marked `tool "<name>"`
  is one, with its `///` as its description and the JSON Schema of its
  params, from `schemars` (ADR 0019, decision 3). The agents module's
  `tasks`, `task` and `send` are `tasks`, `read` and `send`. A
  `was "<name>"` after it keeps a name the tool had answering, in no
  list (ADR 0138, decision 5): `tasks` was `threads`. A `seldom` after it
  says an Agent does it seldom: a command of `banda` by the tool's name,
  which `banda mcp` does not list (ADR 0173, decision 4), as the keys
  module's `keys_bind`. A `harmless` after it says of one that acts that
  it destroys nothing that was kept and reaches no one outside Banda (ADR
  0219), as `ask`.
- **Panes.** They reach the engine only through the API.

**Modules connect only by commands and events.** Here is an example, once
Chat exists:

1. A Person writes "@agent do X" in a Room.
2. Chat publishes an event that a message with a Mention was posted.
3. Agents turns that event into a request for the Agent, and the Agent works
   through a turn.
4. Agents publishes "the Agent answered", and Chat adds the answer to the
   Room.

If Chat is removed, Agents still works through its own Thread.
