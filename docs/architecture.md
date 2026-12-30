# Architecture

Read this map whole, then the `README.md` of each part you change.
Update that page with its code in the same PR, and this map when the
shape changes. The [glossary](../GLOSSARY.md) gives the words and the
[ADR index](adr/README.md) lists the decisions that still bind.
The [vision](research/2026-11-06-architecture-vision.md) accepted on
2026-11-06 guides new ADRs. This map follows the code.

## Three levels

```
Processes            window · engine · Harness · CLI     UNIX: one job each, text protocols
Kernel and modules   kernel + bounded contexts           strategic DDD
Inside a module      rules · store · operation           tactical DDD where invariants are real
```

## Processes

```
banda (Electron)    window: tiling, Panes (React + shadcn/ui)
      │ engine API: JSON over WebSocket, types generated from Rust
banda serve         the engine: one process per machine; owns the data
      │ ACP over stdio              ▲ MCP: modules' tools for Agents
Harness (Claude Code, Codex, …) ────┘
banda call/follow   the CLI: the same API, for people, scripts and Agents
```

- Each process does one job, speaks an explicit protocol, and can be
  replaced. The window may be Electron or a browser. The engine may run on
  this computer or on a server. The Harness may be any ACP agent.
- Everything the window can do, the CLI can do.
- Inside the engine there are no services: it is one process, with one
  SQLite writer per Project. Modules are crates in one binary.

What `banda` does as each of them, the engine's door, how the engine
outlives the window and how an Agent reaches Banda are in
[`engine/README.md`](../engine/README.md).

## Kernel

The kernel holds only what every module needs, and it names no module.
Each part, with its rules, its methods and its ADRs, and what each file
holds are in [`kernel/README.md`](../kernel/README.md).

| Part | What it does | Code in `kernel/src/` |
| --- | --- | --- |
| Project | A folder on disk and its data in the engine's; `projects.*` make, add, rename and forget one | `project.rs`, `projects.rs` |
| Trust | A Project is trusted or not, and only the Person changes it | `projects.rs`, `foreign.rs` |
| Event log | Append-only typed facts, one log per Project, which windows and the CLI follow | `events.rs` |
| Durable listeners | A named listener resumes at its cursor and keeps later facts behind a failed write | `cursors.rs` |
| Access decision | One function says whether a Participant may do an action, by their role on the machine (admin, member, viewer), before any module code runs; the members are the kernel's facts in the machine's log (ADR 0179) | `access.rs`, `members.rs` |
| The Project wall | An Agent's pass calls only in its own Project; a module carries a command or a read to another only to a method that takes it, and so does a machine of the network at the door (ADR 0166); to another machine an Agent goes as the owner's only from the owner's own Task, and from any other as the Persons its Task is for, which that machine judges (ADR 0179; ADR 0166); a machine's own word runs only a method marked for it, as no Person (ADR 0182) | `access.rs`, `project.rs` (`deliver`), `peers.rs` (`road_for`), `router.rs` (`carried`), `tests/deliver.rs`, `tests/door.rs` |
| This machine | One more store, for the modules whose data holds every Project's | `scopes.rs`, `kernel.rs` |
| Tables by prefix | A module's SQL reaches only the tables of its own name | `tables.rs` |
| Identity | A port: which Participant a connection's token names | `api.rs` |
| Devices | A port for the door: this machine's host key and the devices it paired | `devices.rs` |
| Environment | A port: where a Project's programs run, and the handle that stops them | `environment.rs`; `Started` in `kernel/system` |
| Copies | A Project's Copies, folders made from its own for a Task to work in apart; a call may name one, and a port makes and removes them | `copies.rs` |
| The fence | What a Harness's programs run behind on Linux, and what its probe found | `fence.rs`, `platform/fence` |
| Passes | An Agent's token: its Project, its Thread and when it ends | `passes.rs` |
| Module registry and API | Routes commands to their module, delivers events, and says what the engine has | `registry.rs`, `api.rs` |
| Streams | Live pieces that are not facts, as what a terminal prints | `router.rs` |
| The window's road | A module asks a window that can (`act`, `browser`) for work that is a window's: the one its Person touched last | `window.rs` |
| An action from anywhere | `banda act ID` and an Agent's `act` run any action by its id | `platform/keys/engine` |
| Receipts and outbox | Every command keeps a receipt, and its side effects run in order | `store.rs`, `outbox.rs` |

Every command goes the command path: its session's queue, a receipt, the access decision,
the module's operation, one transaction, the answer, the publish, the outbox.

## Where data lives

| Where | What |
|---|---|
| The Project's folder | the files of the work |
| Text files | the Harnesses, in the config folder; the look (`look.toml`, themes) and the sidebar (`sidebar.toml`, presets), the browser (`browser.toml`), how Threads start and messages to an Agent are sent (`agents.toml`) and how the Tiling behaves (`tiling.toml`) in `~/.config/banda/`. Layouts and keys join them later |
| The Harness | its session, context and sign-in. We keep only its session ID, as evidence |
| The OS keychain | secrets you give Banda. Its database never holds them |
| The engine's state folder | the owner's ID; how its last run went (`run.json`); the passes, hashed (`passes.sqlite3`); while the engine runs, its port and per-run secret |
| The window's storage | the view of the workspaces: the one on screen, each one's focused column, each column's shown Pane, the Panes that had the focus before and a card's side whole, and Solo as this device chose it; whether the sidebar shows; which Panes an Agent opened the Person has looked at |
| `machine/` SQLite, in the engine's state | this machine's, in no Project: each device's workspaces, their columns, each Pane with its Project and the widths (ADR 0025; ADR 0127, decision 3) |
| `projects/<id>/` SQLite, in the engine's data | Threads, Questions and answers, the Agents' queue, Databases' records, receipts, events, outbox |
| `projects/<id>/images/` and `files/` | the bytes of the images messages carry, one file per image, the SQLite saying what each is and which message carries it; the files a message keeps (a dropped file, a long paste), which each Thread's session gets as an extra root |

What an event, a migration and an ID are is in
[`kernel/README.md`](../kernel/README.md#events-migrations-and-ids).

## Modules

A module is a bounded context with its own words, its own data and its own
contract. It is one folder: an App's in `apps/`, the platform's in
`platform/` (ADR 0062, decision 11).

```
<name>/
  engine/      Rust crate: rules · store · operation · adapters
  pane/        React package: its window part, one defineModule
  app.toml     id, kind, name, version, api, from Banda, settings, what stays
               on its machine, legacy prefixes, needs (hears), readers, own, unstable marks
  window.json  its window part as the engine reads it, written by the window's tests:
               what `banda modules` prints, as each Pane kind's lucide
               icon, and the kinds that open as a Group of their own,
               stand on their Project's workspace, or are lists
```

A module declares itself in its code and a short `app.toml`: its engine
part is the `Module` it gives the kernel, its window part one
`defineModule` exported from its Pane package. What each field means,
what `app.toml` holds and how the engine gathers the one list of Apps
are in [`apps/README.md`](../apps/README.md).

Its contract is everything it shows outward: the methods it accepts,
the events it publishes, its tables, the tools it offers Agents, and its
Panes. Modules connect only by commands and events, so one removed
leaves the others working
([`apps/README.md`](../apps/README.md#a-modules-contract)).

| Module | What it is | Its page |
| --- | --- | --- |
| agents | Threads, turns, Questions, Visuals, sub-agents, and the ACP adapter | [`apps/agents`](../apps/agents/README.md) |
| browser | Chromium in a Pane: the Person's tabs in the window, and a Project's in a Chromium of its machine | [`apps/browser`](../apps/browser/README.md) |
| clock | The day and the time on the bar | [`apps/clock`](../apps/clock/README.md) |
| files | Any folder as a Finder shows it, a file in its Pane, and Quick Look | [`apps/files`](../apps/files/README.md) |
| git | The Project's folder as git sees it: its changes, diffs and commits | [`apps/git`](../apps/git/README.md) |
| pulls | The pull requests linked to a Project's Threads | [`apps/pulls`](../apps/pulls/README.md) |
| terminal | A program on a PTY, run as the Person, drawn by Ghostty | [`apps/terminal`](../apps/terminal/README.md) |
| apps | The Apps on this machine, and those installed from a folder | [`platform/apps`](../platform/apps/README.md) |
| bytes | A file's bytes by a token, from the machine that has the file | [`platform/bytes`](../platform/bytes/README.md) |
| network | The Person's machines and devices as one network: the devices this machine lets in at its door, its host key, and the log the machines share (ADR 0164) | [`platform/network`](../platform/network/README.md) |
| harnesses | The machine's Harnesses, their Accounts and their usage; its Pane draws the accounts' screens in the agents App's slots (P5-4) | [`platform/harnesses`](../platform/harnesses/README.md) |
| keys | Every action with its keys, and the lines of keys.toml that bind them | [`platform/keys`](../platform/keys/README.md) |
| look | How Banda looks on a machine, resolved from its files: `banda look` prints it, and its engine serves it (ADR 0146) | [`platform/look`](../platform/look/README.md) |
| machines | A machine's name and icon, its battery, and no idle sleep while Agents work | [`platform/machines`](../platform/machines/README.md) |
| notifications | Whom a machine tells that a Task calls them, and on which of their devices (ADR 0196); toasts, the desktop's notifications, and the bell on the bar | [`platform/notifications`](../platform/notifications/README.md) |
| problems | What broke in Banda itself, kept on this computer | [`platform/problems`](../platform/problems/README.md) |
| screen | The screen of this machine in one picture, taken by the engine for an Agent | [`platform/screen`](../platform/screen/README.md) |
| settings | Banda's settings files through the engine, for the window, `banda settings` and an Agent, and the one writer that changes them (ADR 0016) | [`platform/settings`](../platform/settings/README.md) |
| sharing | The one part that reports anything to Banda's makers, and only what the Person turned on | [`platform/sharing`](../platform/sharing/README.md) |
| updates | Each machine updates its own Banda, with or without a window | [`platform/updates`](../platform/updates/README.md) |
| workspaces | How this machine's Panes are arranged, and where a Pane opens | [`platform/workspaces`](../platform/workspaces/README.md) |

Chat (Room, Message, Mention) and Databases (Database, Field, Record,
View) come later.

## Inside a module

- **rules**: pure decisions and state machines, with no database, clock or
  randomness. Plain tests cover them.
- **store**: SQL, with one writer per table.
- **operation**: the way in. A command goes through the rules and the store,
  and the events come out, all in one transaction.
- **adapters**: at the edge. ACP and native Harness protocols, the clock and
  IDs live here.

A module gets this ceremony only where an invariant lives; plain records stay plain.

## Harnesses

Threads, turns, tool calls and Questions are Banda's model, and ACP is
the adapter to every Harness: Claude Code and Codex go through it too.
The adapter, its capabilities and the modes are in
[`apps/agents/README.md`](../apps/agents/README.md#harnesses).

## Window

```
client/desktop                      Electron main: starts the engine, serves the page, hands it the address
client/desktop-kit                  what a module's part in main may use of main: its services, dialogs, errors, the bridge's answers, the relay of the byte host to the engine
client/web                          the page: the bar, sidebar, Task card and overview in `next/` (ADR 0188), the view of the engine's arrangement, actions and Pane registry
client/core                         the core every client shares, with no DOM: Here, the stores read by selector, what an action runs with, the device's words and its port (`Device`), the hosts, the look's store (`look.ts`), what the device keeps of a machine "as of" (`cache.ts`)
client/ui                           shadcn/ui (preset b0, on Base UI), Banda's Mark and sounds, and the Pane contract
client/phone                        the phone's native frame (Expo, outside the pnpm workspace): the same client on `platform/link` (ADR 0202)
client/ghostty                      T3 Code's Ghostty adapter: a terminal on a canvas
apps/*/pane, platform/*/pane        each module's Panes
apps/*/desktop, platform/*/desktop  a module's part in Electron main
```

The detail of each part is beside its code:

| Part | Its page |
| --- | --- |
| Electron's main process: how the window finds the engine, the menu bar on macOS and the tray on Linux and Windows, what a packed Banda runs, `window.banda` | [`client/desktop/README.md`](../client/desktop/README.md) |
| The page: a Pane, the Window, the workspaces, the actions, the sidebar, the bar's Mark, calls and sounds | [`client/web/README.md`](../client/web/README.md) |
| How Banda updates itself, and `scripts/install.sh` | [`platform/updates/README.md`](../platform/updates/README.md) |
| The browser's pages | [`apps/browser/README.md`](../apps/browser/README.md) |

## Repository

```
banda/
  kernel/             Rust: Project, event log, access, registry, API; base/ its IDs and refusal, for code that runs without it; system/ the system layer under it: files, processes, watching, HTTPS
  engine/             the banda program: serve (the kernel and its modules), call, follow, look, skill, mcp, menu
  apps/               each App's module, one folder each (ADR 0062, decision 11): the table under Modules
  platform/           what the Apps stand on; it names no App (ADR 0062): its modules are in that table, and beside them
    skill/            Rust: the Banda skill, its core and the topics it gathers (ADR 0012)
    tiling/           Rust: the Tiling's model, a leaf the engine runs; wasm/ the file the window loads it as (ADR 0135)
    git-cli/          Rust: how Banda starts git: its own bookkeeping, which runs no program a repository names, and the acts the Person asks for
    environments/     Rust: where a Project's programs run, the adapters of the kernel's Environment port: local (ADR 0084), and the terminals' holder, `banda hold`, which lives apart from the engine (ADR 0175)
    fence/            Rust: the fence a Harness's programs run behind on Linux, and `banda fence`, its launcher and probe (ADR 0083)
    link/             Rust: the phone's link to a machine's door, and the dial's settings the network module reads; ffi/ its exports, with no logic (ADR 0202)
    forge/            Rust: a pull request or an issue on a forge and its one written form, its URL; the kernel's architecture test holds that no other crate reads or writes one
  client/             the window: its folders are under Window, above
  sdk/contract/       the engine's API for TypeScript: generated types and the client
  site/               banda.so: static Astro pages drawn with Banda UI, served by Vercel (ADR 0128)
  tools/fake-agent/   a scripted ACP agent for tests and window checks; it replays recordings too
  scripts/check.sh    every check a change must pass
  scripts/try.sh      builds a tree and opens a window of its own from it, to click through
  scripts/local.sh    starts a checkout's window in a systemd unit of its own (ADR 0086)
  scripts/layout.sh   moves the old folders where ADR 0062 puts them, on a branch made before too
  docs/               adr/ · architecture.md · design/ (the look, and the kit for mocks) · research/
  GLOSSARY.md
```

## Checks that hold the shape

A border is real when a check holds it. Each list of what a check still
allows only falls, and `scripts/lists.mjs` holds each marked one.

| What is held | The test | Its detail |
| --- | --- | --- |
| The kernel names no module, and says the words of the product only where a list that only falls holds them; the glossary's table of modules is the modules there are; no module reads another's tables; who still writes a fact undeclared, by its kind's string, a list that only falls (`facts!`); what the platform's Rust still names of an App, and the engine of a Pane's kind, lists that only fall; no App names another, and hears one only as its `app.toml` declares; only `agents` asks an installed App's call by a name it is given (ADR 0226, `asks-an-app`); which crates depend on an App's; who asks for the machine's owner outside `access.rs` (ADR 0179), and who asks by hand whether its caller is an Agent (ADR 0162); lists that only fall of the unbounded channels, the connections out, the files written, the home read outside the places port (`engine/src/places.rs`) and a Harness named outside its registry (`platform/harnesses`) and adapter (`acp.rs`); what a module's author faces does not widen, nor each kernel module's `pub` items; only the network module depends on age, and only it and the link (`platform/link`) on iroh, what names iroh outside its relay's adapter and what network trait the engine implements but the hello it lends, lists that only fall; what names a pull request's or an issue's page outside `platform/forge`; only the network module's `ssh.rs` starts `ssh` (#3380), and only the CLI's move names `cli-hosts.json` (`cli-hosts-named`, `only_the_cli_s_move_names_cli_hosts_json`); no Rust source or test file grows past its size, nor the kernel and the engine's crate past theirs; the kernel builds with the crates it lists, and its system layer (`kernel/system`) with its own, none of them Banda's, and shows its own `pub` items; which crates take the system layer, a list that only falls, and none but the kernel names its kernel door | `kernel/tests/architecture.rs`, `kernel/src/listens.rs`, `engine/src/apps.rs`, `engine/src/modules.rs` | [`kernel/README.md`](../kernel/README.md#checks) |
| No code of the engine starts a process but `banda-environments`, and who makes a `Program`; only `said.rs` prints a CLI command's result and ends it, and no new command names a method by hand (ADR 0171); every method that acts is an Agent's tool or says why it is none (ADR 0173); each method's right, act, kind, tool, pass and guest are a row of `engine/src/rights.tsv`, rewritten by a test, and a method that acts and is no command is one of a list that only falls | `platform/environments/tests/architecture.rs`; `engine/src/said.rs`'s, `command.rs`'s and `apps.rs`'s tests | [`kernel/README.md`](../kernel/README.md#checks); [`engine/README.md`](../engine/README.md) |
| The phone's frame imports the contract and the core and nothing of the page or a Pane, names no iroh, and installs under the repository's pnpm settings | `client/phone/src/architecture.test.ts` | [`client/phone/README.md`](../client/phone/README.md#checks) |
| The Tiling's model brings no store, runtime, file's reader nor randomness, so it builds for a client | `platform/tiling/tests/leaf.rs` | [`platform/workspaces/README.md`](../platform/workspaces/README.md) |
| The fence makes real namespaces | the fence's tests, CI's `fence` part | [`kernel/README.md`](../kernel/README.md#checks) |
| A Pane imports only the API, `@banda/ui`, React and its icons, but a list that only falls | `client/ui/src/testing/panes.test.ts`, one walk over every `pane/src` | [`kernel/README.md`](../kernel/README.md#checks) |
| The browser Pane's shell, its machine tab and the docked tab (`Shell.tsx`, `MachineTab.tsx`, `DockedTabs.tsx` and what they load) take no value of the Person's pages, Electron's | `apps/browser/pane/src/architecture.test.ts` | [`apps/browser/README.md`](../apps/browser/README.md) |
| Only `modules.ts` and the bridge's table name a module's package; nothing more animates a size or a place; ADR 0087's ratchets; who reads `window.banda`, and only the phone's adapter names its bridge; what the core imports; where the page folds a fact; who reads an Item, who what a Thread's Agent started (`web-started-readers`), and who a Task's title by its ID (`web-title-readers`); where it decides by itself whether to tell of a call; no TypeScript file grows past its size; only the Window's root layout and a Task's own window take the card's parts (`card/`), which take neither; the sidebar's border | `client/web/src/architecture.test.ts`, `client/web/src/sidebar/border.test.ts` | [`client/web/README.md`](../client/web/README.md#checks), [the sidebar's](../client/web/src/sidebar/README.md#checks) |
| Every key of every settings file has a value and is reached in Settings, drawn by one section or found by the search; what only the Person changes is refused for an Agent | `platform/settings/engine/src/lib.rs`'s tests, `client/web/src/settings/sections.test.ts`, the settings engine's tests | [`platform/settings/README.md`](../platform/settings/README.md#checks) |
| A colour, corner, type size, shadow, layer or length off Banda UI, or a measure off its set, is refused; a rule with `:has` styles the element that has, no other | `client/web/src/look.test.ts`, `has.test.ts` | [`client/web/README.md`](../client/web/README.md#checks) |
| Main runs an effect only in `main.ts` and two listed places; the bridge does not grow, and its leaves with knowledge only fall; where the window judges reach to another machine, and where main starts `ssh`, only fall (#3045, #3380) | `client/desktop/src/architecture.test.ts` | [`client/desktop/README.md`](../client/desktop/README.md#checks) |
| The adapter says to a Harness what the recordings say; only `acp.rs` speaks ACP, Agents talk through `talk.rs` alone, the store and the model call no rule, and only the store makes SQL on a turn's rows but a list that falls, only the turn core names a turn's states, the contexts reach each other only as listed, and each word another Project carries in has a listed door; the agents Pane calls only the listed methods of the harnesses module (`agents-harnesses-calls`) | the agents engine's replays and `tests/architecture.rs`, `apps/agents/pane/src/architecture.test.ts` | [`apps/agents/README.md`](../apps/agents/README.md#checks) |
| The network module's internal contexts (`core`, `membership`, `reach`, `provision`, `push`) reach each other only as listed (`network-core-files`, `network-context-edges`), and `log.rs` and `push.rs` stay isolated | `platform/network/engine/tests/architecture.rs` | [`platform/network/README.md`](../platform/network/README.md#checks) |
| The Apps of the apps module's tests are App API 1's goldens: none changes unsaid (ADR 0147) | `platform/apps/engine/tests/goldens.rs` | [`platform/apps/README.md`](../platform/apps/README.md) |

- **Module tests** run through the module's interface: commands go in and
  events come out. Nothing past the interface is mocked.
- **Checkpoints** (ADR 0014, decision 3). With `BANDA_CHECKPOINTS` set,
  as `scripts/check.sh` sets it, the agents module's tests write each
  Thread they read: its first view, the facts after it, and its last
  view. The Pane's tests apply those facts to the first view and must get
  the last one, what a Person may do with each turn (`can`) included.
- **End to end.** Playwright drives the Electron window against a scripted
  fake ACP agent, and its screenshots let Agents check the UI themselves.
- **Speed budget.** A window test measures start-up time, memory and input
  latency, and writes them to `client/desktop/test-results/speed.json`. Its
  budgets are loose: they catch a regression.
- **`scripts/check.sh`** runs every check in the order a failure is
  cheapest to find. It also fails when `cargo test` changes a file of the
  checkout, as the generated types, so nothing stale passes on a retry.
