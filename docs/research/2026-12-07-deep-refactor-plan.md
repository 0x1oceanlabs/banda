# A deep audit, and a plan of refactoring before Banda Cloud, people's accounts and the phone

Research, 2026-12-07. An audit and a proposal, not a decision: Roma's calls
come first (§9), then ADRs, then PRs. No code changed in this work.

**Roma answered the calls that shape it on 2026-12-07**, and they are
folded in: on a company's computer each Person has a machine of their own
and the team has one, where people work together from the first day and
come in by an invitation, with no service of ours (§5.5); the phone is a
React Native shell, and a Pane is a page in it (§5.6). §9.2 keeps what
was asked, what was answered and what is still open.

It serves principles 1 (three actors), 4 (the engine is the operating
system, the client is the browser), 5 (a network with no centre), 6
(everything can run on the Person's own machines), 8 (a team is new
rights, not a new model) and 9 (where the work runs makes no difference)
of
[what we build](../what-we-build.md), and stories 1, 4, 5 and 6.

## 0. Status, sources and limits

- **Read at** `origin/main` `f242686eb` (2,251 commits since 2026-10-31,
  172 ADRs), on the branch `audit/deep-refactor-plan`.
- **How.** Ten read-only auditors, one zone each: the kernel and the
  engine; access, identity and machines; the protocol and the contract;
  data and operations; `apps/agents`; the other Apps; `platform/`; Electron
  main; the page, `client/core` and `client/ui`; tests and CI. Each was
  handed the earlier audit's hypotheses and told to look for
  counter-evidence. Their full reports, some 5,800 lines with every
  `file:line`, are kept outside the repository, in
  `~/Banda/artifacts/deep-refactor-plan/` (`01-kernel-engine.md` to
  `10-tests-ci.md`).
- **What I checked myself**, by reading the code named: every row of §3
  marked ✓, the numbers of §2.4 and §2.5, and the hypotheses' verdicts in
  §0.1. A row marked ○ rests on one auditor's reading. A row marked ~ is
  inferred from the code's shape and was not run.
- **Nothing was built, run or measured.** Sizes of real stores, frames and
  logs, start times, a run in a container, and the fence in a container
  are all unmeasured. §9.3 lists what was not checked.
- **It builds on** [the architecture vision](2026-11-06-architecture-vision.md)
  (§3 its weaknesses, §9 its plan), [the roadmap](2026-11-08-roadmap-in-slices.md),
  [the Person's network](2026-12-06-the-persons-network.md) and
  [Banda Cloud](2026-11-06-banda-cloud.md). Where this page uses an ID of
  the vision's (A1, B7, E3 …) it means the vision's step. Its own steps
  are `P<phase>-<n>`.

### 0.1 The earlier audit's hypotheses, checked

| Hypothesis | Verdict | What the code says |
|---|---|---|
| `apps/agents` holds several bounded contexts, glued by one `Fact` and `store.rs` | **true**, sharper | Nine contexts, not twelve (the queue, skills and Copies are not contexts). 51 facts, not ~53. The store is the stronger glue: `agents_threads` has 29 columns from at least 9 contexts; `store.rs` has 169 public functions and calls rules upward in 5 places (`apps/agents/engine/src/store.rs:1111,2346,2412,3129,3288`) |
| Claude's specifics leak into `crews.rs`, `skills.rs`, the Pane | **mostly false in Rust** | Four small literals outside `acp/`. True in the Pane: the Harnesses' account settings live in the agents Pane (28 of 31 hits) |
| A module's registration is shallow: `Module` ~25, `ModuleProject` ~50, `Call` 9 optional fields, `call(&str, Value)`, raw rusqlite | **half true** | Widths are real and growing (25, 46, 12 fields with 8 `Option`s; a month ago 14, 21, 5). But `methods!` hides `call(&str, Value)` behind one typed line a method, and the tables authorizer holds `Tx::sql()` to the module's own tables |
| The write path is deep | **true** | The best module in the code base (§8) |
| Side effects bypass the outbox: ~120 `spawn`, ~480 file writes, no ratchet | **partly true** | Non-test: about 109 task spawns and about 240 to 260 file-write places in modules. Only `agents` and `sharing` enqueue. But every command has a receipt, so a crash answers `may_have_run` and never runs twice. Processes **are** ratcheted (`platform/environments/tests/architecture.rs:30`); file writes, tasks and channels are not |
| Remote machines live in Electron main, with ssh code again in the engine | **true, and already decided** | `client/desktop/src/hosts.ts` is 3,055 lines; `engine/src/there.rs` writes the same parser and pins again. ADR 0164 moves the list into the engine; steps 1 and 2 are merged, the window does not read the network yet (#2424 open) |
| No model of access | **true** | `decide` refuses every Person but the machine's owner (`kernel/src/access.rs:47-49`). The seam is right: one function, and all 300 methods already name a `Right` |
| No versioning or upcasting of events | **half true** | `Event` has `version` and `author` (`kernel/src/events.rs:21,24`). Every version is 1, no code reads it, and kind and payload are `String` and `Value` |
| Unbounded queues in `kernel/src/api.rs` | **half true** | Engine to client is bounded with backpressure (`api.rs:654`, 1,024). Client to engine is not (`api.rs:722,816`) |
| The protocol is matched exactly | **true in effect** | The door takes a range but offers `[1,1]` (`kernel/src/devices.rs:89-92`); the API demands equality (`api.rs:584`); `PROTOCOL` has not moved since the first commit (`kernel/src/lib.rs:198`) |
| The durable log holds stream chunks, with no compaction | **true** | Every 80 ms of a reply appends a fact (`apps/agents/engine/src/transcript.rs:39`), and triggers refuse any delete (`kernel/src/store.rs:73-76`). But a client does not replay the log: it reads a view with `at` and follows from there |
| Workflows run in the client (`apps/git/pane/src/chain.ts`) | **half true** | `git.act` (commit, push, pull) is the engine's and ends after the window closes. The Pane runs the steps before it (`git.prompt` → `agents.write` → `git.written`) and holds the run. Four more client-run sequences exist (§3, C7) |
| `defineModule` is 15 slots; Task-stand rules are duplicated; stores mirror the engine; god files | **mixed** | 13 slots (`client/ui/src/module.ts:632-648`); it is a manifest by design. The duplication is real and half removed (ADR 0169, steps 5 and 6 open). `banda-mark.tsx` is drawing, not rules. Three real folds: one Task, the Task list, items and calls |
| An Agent's browser tools need a window | **false since ADR 0132** | The nine tools run on a headless Chromium through a Node driver (`apps/browser/engine/src/driver.rs:101-114`) ○ |

## 1. Summary

### 1.1 The state of the base

The base is sounder than its size and speed suggest, and uneven. Its
**core is deep and should not be touched**: the write path (receipts, one
transaction, the outbox), durable listeners, the tables authorizer,
`methods!`, the door's handshake, passes, the Environment port, the
Tiling's model, `client/core`'s router, and the engines of git, files,
terminal and pulls. Ten of the vision's steps are closed (A3 to A8, D4,
S3, the hashed passes, the door). The debt is not spread evenly: it sits
in five places, and each is one assumption deep rather than a thousand
small faults.

The three steps ahead ask three different things of it, and they are
nearly independent:

- **Cloud** asks that the engine run on a server no one sits at: the
  work is *around* the process, not in the kernel.
- **Authorization** asks for a second Person inside the kernel's one
  access path.
- **The phone** asks that the window stop doing the engine's work.

### 1.2 The five problems

1. **One Person is one OS user is the machine's owner, in every layer**
   (blocks authorization). Each engine mints its own owner
   (`engine/src/places.rs:411-423`); `decide` refuses any other Person;
   every paired device acts as the owner
   (`platform/devices/engine/src/lib.rs:1246`); a Person names any path on
   the disk (`kernel/src/reach.rs:36-51`); the GitHub token is one static
   for the process (`kernel/src/gh.rs:47`); all 11 engine modules of the
   platform are the machine's; a Task's seen, archived and Later marks are
   single columns (`apps/agents/engine/src/store.rs:200-212`). The record
   of who acted is two columns, with no device and no session
   (`kernel/src/store.rs:67-68`), in a log that is never rewritten.
2. **The window still does work that is the engine's** (blocks the phone,
   and half of Cloud). Who is told is decided in the page: `notifications`
   has no engine part. The engine asks "the window", and one window holds
   that road (`kernel/src/window.rs:141-146`). A terminal's program is
   stopped by the page (`client/web/src/window/let-go.ts`). A setting is
   written by a CLI child of Electron main
   (`client/desktop/src/settings.ts:39-50`). A file's bytes have only an
   `app://` address. A door may only be under `ts.net`
   (`client/desktop/src/hosts.ts:146-147`). The list of machines is main's.
   Where a Task stands is half in TypeScript, in the DOM kit
   (`client/ui/src/status.ts`).
3. **The engine is not ready for a server yet** (blocks Cloud). It listens on
   loopback by a constant (`engine/src/places.rs:32`). Every Project opens
   at start and none closes. The command road has no bound. There is no
   request record, no measure and no health answer; no backup or
   consistent snapshot; no profile of modules, so a server loads the
   screen, keep-awake and the updater. A restart cuts every running turn
   (`apps/agents/engine/src/lib.rs:2594-2604`), so each deploy stops every
   Agent. The fence is off unless `BANDA_FENCE=on`
   (`engine/src/fence.rs:114-116`) and separates no one from another.
4. **Contracts whose versions mean nothing yet** (makes all three dear).
   Facts have no declared shape; `PROTOCOL` never moved and the contract
   check looks one commit back, at methods only; 48 methods that act keep
   no receipt and leave no record (`kernel/src/router.rs:378-394`); a Task
   opens as one frame with no page
   (`apps/agents/engine/src/store.rs:2223-2229`); the App API is called
   frozen while its three ADRs are "proposed".
5. **The middle layer widens, and the checks that should stop it do not**
   (makes every step above slower). `Module`, `ModuleProject` and `Call`
   nearly doubled in a month; the engine crate grew from 2.4K to 17.6K
   lines with features in it; in `apps/agents` 36 of 51 files form one
   cycle. "The lists only fall" is words: the process list rose from 9 to
   31 places. And `main` is not reliably checked: over 52 hours, 73 of 162
   pushes to `main` had their run cancelled and 18 of the 89 that ran were
   red ○.

### 1.3 The order

| Phase | What | It unblocks | Needs Roma first |
|---|---|---|---|
| **0. Ground** | CI that checks `main`; ten ratchets with today's numbers as their lists; the access table as a file | every phase | no |
| **1. The engine works alone** | The window's second doors close: bytes, settings, machines, calls, the device road, where a Task stands | the phone; a server no window serves | two steps (P1-7, P1-10) |
| **2. The engine runs on a server** | A server profile, a listener, bounds, the request record, backup, restart without cutting turns. **2b: many machines on one computer**, one for each Person and one for a team | Cloud: the Person's own server, a company's computer, then our hosts | P2-8; short ADRs for P2-2, P2-3 and 2b |
| **3. Who acts** | 3a, unseen: one caller of `decide`, the origin on every record, `projects.*` on the write path, reach as a policy. 3b: members and roles, and a Person who comes in by an invitation | people working together in a team's machine; authorization | 3a: one short ADR. 3b: the members ADR, now first in line |
| **4. A thin client on a weak link** | A Task read in pages, bytes over HTTP, versions that mean something, declared facts, views from the engine. **4b: what a native shell needs of the page** | the phone on a mobile network; an older client | P4-6; the phone's ADR |
| **5. Structure** | `apps/agents` split inside; the module interface held; features out of the engine crate | the pace of 1 to 4 | no |
| **6. The App API** | Narrow it before a stranger's App depends on it | Apps from elsewhere | the status of ADRs 0126, 0147, 0148 |

Phases 1, 2 and 3 run side by side after phase 0: they touch different
files (the window and the platform; the engine crate; the kernel). Phase
5 runs under all of them, a step when a phase touches its files.

**The order of the work** (Roma, 2026-12-07). First the lines that run
now are closed. Then everything that is the architecture as a whole is
built and refactored together, a slice at a time: the server, several
people, and the phone's app. So this plan starts on a base with no line
half done, and a step of refactoring is taken with the slice that needs
it, not ahead of it. A line is closed when it stands on a slice that
works, its open PRs are merged or closed, its tail is an issue, and
`docs/now.md` says so. Two steps need not wait for that: P0-1, which
checks the lines as they close, and the members ADR, which is words.
P3-3 is the first step after, as every week adds records that do not
say where they came from.

Two calls shape the plan, and Roma made both on 2026-12-07 (§9.2):

- **An engine is a wall, and one computer holds many.** On a company's
  computer each Person has an engine under their own OS user, and the
  team has one more, for the Projects people share. ADR 0081, decision
  10, stands: never one engine for many tenants. So the wall between
  people is the operating system's, the kernel learns no tenant, and an
  Environment for each Person (P2-10) leaves the critical path.
- **People work together from the first day**, so members and roles
  (phase 3b) are no longer the far end of the plan: they run beside phase
  2, and the members ADR is the first to write. People come in by an
  invitation at the door; an identity from Banda Cloud or a company's own
  is a later adapter.
- **The phone is a React Native shell around the page**, in three stages:
  the shell, then a native input, then a native list. A Pane stays a page.
  Everything in phases 1 and 4 is needed for it; a second drawing of every
  Pane is not.

### 1.4 The tracks

Roma, 2026-12-08. The plan is held by tracks, each a label
`track:<name>` and one plan issue on GitHub; a slice is a sub-issue of
its plan, and the issue is where a step stands, not this page.

| Track | What it holds | Of this plan | When |
|---|---|---|---|
| `ground` | CI that checks `main`, the ratchets, order on GitHub | phase 0 | now, short |
| `agents` | An Agent's work, Agents writing to each other, and what wakes a Task, as deep modules: the rails a proactive Agent will run on | P5-1 to P5-5, P2-8, and ADRs 0159, 0166, 0168 and 0169 as they stand | now |
| `server` | The engine on a server, many machines on one computer, members and roles | phases 2, 2b and 3 | now |
| `cloud` | First reach: the transport as a port, iroh, a relay (ADR 0081, decision 4). Then the account, the directory of machines, push | P3-15, P4-11's gateway; the rest is ADR 0081's and designed there, not here | now, after a spike |
| `client` | The engine works alone; a thin client on a weak link | phases 1 and 4 | now |
| `browser` | The browser's Pane and its tools, put in order | P5-10 | now, beside the others |
| `phone` | The shell, the input, the list | phase 4b | after `client` |
| `ux` | How windows are arranged, made again from what the Tiling taught | none: a design first | after `client` |
| `arc` | A proactive Agent that lives in Banda, dictation and a voice: research first | none | after `agents` |

Three of the six that run now ask for Roma's decisions: `server`,
`cloud` and `agents`. So phase 5's steps in `apps/agents` are no longer
"when touched": they are a track of their own, as a proactive Agent
needs exactly what they cut apart. It reads where every Task stands
(ADR 0169), writes to a Task (ADR 0166), is woken by an event (ADR 0159,
0168, Later) and acts as its Person does (ADR 0162).

## 2. Numbers

### 2.1 Size by part

Lines of `.rs`, `.ts`, `.tsx`, `.mjs`, `.js` and `.css` under git, tests
included, generated types left out (`git ls-files | xargs cat | wc -l`).

| Part | Lines | Part | Lines |
|---|---|---|---|
| `platform/` (20 parts) | 100,742 | `apps/git` | 15,052 |
| `apps/agents` | 96,652 | `sdk/` | 9,000 (+ 14,779 generated) |
| `client/web` | 72,170 | `client/core` | 8,528 |
| `client/desktop` | 65,705 (41,203 of it end to end) | `apps/terminal` | 7,502 |
| `client/ui` | 34,843 | `client/ghostty` | 7,326 |
| `kernel/` | 29,105 | `apps/pulls` | 6,010 |
| `apps/browser` | 27,296 | `tools/` | 4,068 |
| `apps/files` | 26,854 | `client/desktop-kit` | 1,078 |
| `engine/` | 23,115 | `apps/clock` | 443 |

Rust 237,613 lines; TypeScript 293,399.

### 2.2 Tests ○

| | Source | Inline tests | `tests/` or unit | End to end | Share | Test functions |
|---|---|---|---|---|---|---|
| Rust | 143,172 | 40,610 | 53,831 | – | 40% | 2,294; 42 `#[ignore]` |
| TypeScript | 171,143 | – | 81,048 | 41,203 | 42% | 2,879 unit; 67 specs, 504 tests |

Thin against risk: `platform/devices` (3,439 lines, no `tests/`, 36 inline
tests) holds pairing and the network; `platform/harnesses` 29%;
`apps/files`' Pane 13%; `tools/fake-agent` (4,068 lines) none; a guest
caller has 3 tests for 8 methods it reaches (`engine/src/apps.rs:1083`).
CI: a PR's run is 16 to 17 jobs and about 125 runner-minutes, median
14.7 minutes, p90 28; 11 of the jobs build the workspace again.

### 2.3 The largest files that are not tests

| File | Lines | What it is |
|---|---|---|
| `apps/agents/engine/src/store.rs` | 5,729 (3,896 before its tests) | 169 public functions over 16 tables |
| `apps/agents/engine/src/lib.rs` | 3,197 | the methods table, and the core commands themselves |
| `client/desktop/src/hosts.ts` | 3,055 | the route (about 1,150), the list of machines (about 1,000), pairing and operations (about 900) |
| `platform/tiling/src/model.rs` | 2,699 | the Tiling's model: pure, deep |
| `platform/devices/engine/src/lib.rs` | 2,637 | pairing, the network, push, the served door |
| `apps/agents/engine/src/model.rs` | 2,442 | 68 exported types: every context's words |
| `client/ghostty/src/t3/surface.ts` | 2,408 | vendored |
| `apps/browser/pane/src/BrowserPane.tsx` | 2,137 | two Panes in one file |
| `kernel/src/store.rs` | 2,131 | the write path |
| `client/ui/src/components/banda-mark.tsx` | 2,091 | drawing |
| `platform/workspaces/engine/src/lib.rs` | 2,063 | 26 commands of one family |
| `platform/harnesses/engine/src/list.rs` | 1,994 | the Harnesses' file |
| `platform/updates/engine/src/lib.rs` | 1,902 | feed, state, switches and the module |
| `client/web/src/settings/MachinesSettings.tsx` | 1,891 | a page with a workflow in it |

Over 1,000 lines, tests cut: 20 Rust files and 12 TypeScript files; over
2,000: 3 and 3 ○.

### 2.4 The width of each module's contract ○

Read from the generated methods table (`sdk/contract/src/generated/does.ts`)
and each module's `methods!`.

| Module | Calls | Commands | Streams | Methods | Tools | Event kinds | Read / act |
|---|---|---|---|---|---|---|---|
| agents | 18 | 48 | 4 | **70** | 12 | **51** | 21 / 49 |
| harnesses | 16 | 12 | 2 | 30 | 13 | 4 | 13 / 17 |
| workspaces | 2 | 26 | 0 | 28 | 4 | about 18 | 2 / 26 |
| files | 12 | 10 | 6 | 28 | 0 | 0 | 15 / 13 |
| devices | 3 | 14 | 5 | 22 | 0 | 1 | 8 / 14 |
| browser | 18 | 1 | 3 | 22 | 9 | 3 | 9 / 13 |
| git | 19 | 0 | 2 | 21 | 0 | 1 | 11 / 10 |
| projects (kernel) | 9 | 9 | 0 | 18 | 0 | 1 | 9 / 9 |
| keys | 11 | 0 | 1 | 12 | 10 | 0 | 4 / 8 |
| terminal | 7 | 0 | 4 | 11 | 0 | 0 | 5 / 6 |
| pulls | 5 | 2 | 1 | 8 | 3 | 11 | 5 / 3 |
| apps | 3 | 3 | 1 | 7 | 0 | 2 | 4 / 3 |
| updates | 5 | 0 | 1 | 6 | 0 | 0 | 1 / 5 |
| problems | 3 | 2 | 0 | 5 | 3 | 3 | 3 / 2 |
| look, sharing | 2, 2 | 0, 1 | 1, 0 | 3, 3 | 0 | 0 | 3 / 0, 2 / 1 |
| screen, window (kernel) | 2, 1 | 0 | 0, 1 | 2, 2 | 2, 0 | 0 | 1 / 1 |
| machines, bytes | 1, 1 | 0 | 0 | 1, 1 | 0 | 0 | 1 / 0 |
| **All** | **140** | **128** | **32** (+ 3 `machine.*` in no table) | **300** | **56** | **about 95** | 119 / 181 |

`agents` is a quarter of the surface. A method's `Kind` says how it is
delivered and `Does` whether it changes anything: git has 19 calls and no
command, yet 10 of its methods act. `clock` and `notifications` have no
engine part. 19 types implement `Module` ✓.

### 2.5 The width of what a module's author faces ✓

| Thing | Today | 2026-11-06 | Where |
|---|---|---|---|
| `trait Module` | 25 methods, 5 required | 14 | `kernel/src/module.rs:77-262` |
| `ModuleProject` | 46 public methods, 8 with no caller ○ | 21 | `kernel/src/project.rs:975-1634` |
| `Call` | 12 fields, 8 of them `Option` | 5 | `kernel/src/module.rs:277-298` |
| `Tx` | 7 public methods | | `kernel/src/store.rs:229-340` |
| `Caller` | 8 fields | | `kernel/src/access.rs:72-101` |
| `Right` | 6 | | `kernel/src/access.rs:14-32` |
| `HostContext`, engine to every module | 14 fields | | `engine/src/apps.rs:58-100` |
| Wire frames | `ClientFrame` 6, `EngineFrame` 8, 10 refusal codes | | `kernel/src/api.rs:110-318` |
| `kernel/src`, `engine/src` | 20,784 and 17,643 lines | 7,137 and 2,447 | |

The window's side: `defineModule` 13 slots; `WindowApi` 18 members;
`PaneKind` 19; `Listed` 35 fields (`client/ui/src/module.ts`,
`client/ui/src/pane.ts:357-480`). The desktop bridge: 80 to 83 functions
by how one counts, about 26 of them functions with knowledge, not the
window's own nature ○.

### 2.6 Side effects

Three counts, by three patterns; read them as ±15%.

| What | Count | Held by a check |
|---|---|---|
| Processes made outside an Environment | 24 files, 31 places, each with its reason | **yes**: `platform/environments/tests/architecture.rs:30` |
| Task and thread spawns, tests cut, in `apps/*/engine`, `platform/*/engine`, `engine` | about 109 | no |
| File-write places in modules, tests cut | about 240 in 50 files (files 55, harnesses 48, agents 31, updates 25) | no |
| File-write places in the kernel and the engine | 70 to 110 (`engine/src/fence.rs` 40) | no |
| `$HOME` or `dirs::` outside the places port | 24 files, 53 places | no |
| Unbounded channels | 12 files, 17 | no |
| Outbox enqueue sites | 11, in 2 modules of 19 | no |

Raw, with inline tests: 258 spawns, 42 `Command::new`, 873 file-write
calls ✓.

### 2.7 The ratchet lists, and their length today ○

About 55 named lists in 8 Rust and 21 TypeScript test files.

| Check | Where | List and length |
|---|---|---|
| The kernel names no module | `kernel/tests/architecture.rs:64` | `NOT_THE_MODULE` 2 |
| The platform names an App | `kernel/tests/architecture.rs:253` | `PLATFORM_NAMES` 5 files, 13 names |
| No App names another | `kernel/tests/architecture.rs:261` | empty |
| A module hears only what it declares | `kernel/src/listens.rs` | 14 declarations in 6 `app.toml` |
| Only an Environment starts a Project's program | `platform/environments/tests/architecture.rs:417` | `ON_THE_HOST` 24 files, 31 places (**was 9**) |
| No crate depends on an App's | `engine/src/apps.rs:680` | `TESTS_TAKE_AN_APP` 8 |
| Acting methods, pass methods, guest methods | `engine/src/apps.rs:952,1020,1083` | 15, 10, 8 |
| Unstable marks | `engine/src/modules.rs:645` | ceiling 1 |
| The Tiling builds for a client | `platform/tiling/tests/leaf.rs:63` | `NOT_IN_A_CLIENT` 7 |
| App API 1's goldens | `platform/apps/engine/tests/goldens.rs:83` | 4 folders |
| The page: 40 lists | `client/web/src/architecture.test.ts` | `WINDOW_LINES` 379 (was 1,401); `SIDEBAR_LINES` 161; `OWN_FRAMES` 21 files; `HOSTS_FOR_APPS` 10 (**was 5**); `CORE_CONSTANTS` 9 (**was 0**); `BY_DOES` 11; `MEASURING` 11; `ASKING_WHERE` 2 files, 11 |
| The sidebar's way out | `client/web/src/sidebar/border.test.ts` | `OUT` 23 files, 39 roads |
| The look | `client/web/src/look.test.ts` | 22 groups, 160 cases |
| Main stays thin | `client/desktop/src/architecture.test.ts:82` | `MAIN_LINES` 374; `RUNS_BESIDE_THE_EDGE` 2 files |
| A Pane's imports | 7 copies in `apps/*/pane/src` | 6 to 7 patterns each; `platform/{apps,harnesses,notifications}/pane` have none |

No check compares a list with its base, so "the lists only fall" is held
by review alone. `docs/architecture.md:226` names the wrong file for the
process check ✓.

## 3. Findings

Severity: **blocker** stops the step named; **important** makes it much
dearer or unsafe; **minor** is ugly. ✓ I read the code named; ○ one
auditor's reading; ~ inferred, not run.

### A. Who acts (authorization)

| # | Finding | Evidence | Severity | Blocks |
|---|---|---|---|---|
| A1 | One owner for each engine, minted at first start; a Project's manifest has an author and no owner or member | `engine/src/places.rs:411-423` ✓; `kernel/src/scopes.rs:182`; `kernel/src/project.rs:47-109` ○ | blocker | auth |
| A2 | `decide` refuses every Person but the owner; its 13 callers each gather `owner` and `trusted` themselves; modules add 40 matches on `Participant::Person` of their own | `kernel/src/access.rs:39-65` ✓; counts ✓ | blocker | auth |
| A3 | Every paired device, a guest too, acts as the machine's owner, with `Run` and `Trust` | `platform/devices/engine/src/lib.rs:1246` ✓; `kernel/src/devices.rs:729` ○ | blocker | auth |
| A4 | "Person" means "the OS user": a Person names any whole path; `bytes.issue` gives a token to anyone who is not an Agent, bound to no device | `kernel/src/reach.rs:36-51` ✓; `platform/bytes/engine/src/lib.rs:170-178` ✓, `:25-27` ○ | blocker | auth, Cloud |
| A5 | One GitHub identity for the process; git acts as the engine's OS user; `pulls.act` merges without reading who called | `kernel/src/gh.rs:47` ✓; `platform/git-cli/src/lib.rs:286-306` ○; `apps/pulls/engine/src/lib.rs:247-256` ○ | blocker for members | auth |
| A6 | The record of who acted is `author_kind` and `author_id`: no device, session, Task or command; Banda's own background writes are signed as the owner; an unknown author kind fails the whole read of a log | `kernel/src/store.rs:60-87` ✓; `kernel/src/events.rs:112-121` ○ | important, and dearer each week: the log is never rewritten | auth (audit) |
| A7 | 48 methods that act are `call`s: no command ID, no receipt, no record. All of git and the terminal; settings writes; `pulls.act` | `kernel/src/router.rs:378-394` ✓; `apps/git/engine/src/lib.rs:178-211` ○; `platform/keys/engine/src/lib.rs:592-672` ○ | important | auth (audit), the phone's resends |
| A8 | A session's identity is asked once and never ends: an API session waits on `pending()`; the hook that ends one is used by the door alone | `kernel/src/api.rs:334-337,603-604` ✓ | blocker for tokens and sessions | auth |
| A9 | Reading is granted once for a whole Project's log; after it the client's own filter picks | `kernel/src/router.rs:572-600` ✓ | blocker for a role that reads part; important for revoking | auth |
| A10 | A Task's marks are one Person's: `seen`, `archived`, `cleared_at`, Later and `stands` are single columns | `apps/agents/engine/src/store.rs:200-212` ✓; `standing.rs:361` ○ | blocker for two members | auth |
| A11 | A Harness's process belongs to (Project, Harness entry), not to who wrote; it gets the token and the ssh agent by the Project's trust alone; `agents.toml` is one for the machine | `apps/agents/engine/src/live.rs:348-419` ○; `platform/harnesses/engine/src/github.rs:28-41` ○ | blocker for members | auth |
| A12 | The kernel's own `projects.*` (18 methods) keep no receipt and write their facts by hand: where members would have to live | `kernel/src/projects.rs:19-93,454-488` ○; `kernel/README.md` "keep no receipt yet" ✓ | important | auth |
| A13 | The page may still get the owner's secret, and then acts as the owner, not as a device | `client/desktop/src/engine.ts:182-206` ✓ | important | auth |
| A14 | With the fence off, an Agent's shell reads `engine.json` and is the owner; the fence refuses root and separates no member from another | `engine/src/fence.rs:114-116` ✓; `platform/fence/src/linux/launch.rs:195` ○ | blocker for any role below owner that can write to an Agent | auth, Cloud |
| A15 | The words collide: Account is a Harness's sign-in; Member is a machine or device of the network; Owner is whose a value is | `GLOSSARY.md` ✓ | minor, but before the ADR | auth |

### B. The engine on a server (Cloud)

| # | Finding | Evidence | Severity | Blocks |
|---|---|---|---|---|
| B1 | The engine listens on loopback by a constant, has no TLS listener, and an invitation is refused without `tailscale serve` | `engine/src/places.rs:32` ✓; `platform/devices/engine/src/served.rs:110` ○ | blocker, small to fix | Cloud |
| B2 | A door's address may only be `https://*.ts.net` or loopback, in main and in the page's policy | `client/desktop/src/hosts.ts:146-147` ✓; `client/desktop/src/os-window/page.ts:83` ✓ | blocker, small to fix | Cloud |
| B3 | Every Project opens at start, in sequence, and none closes: one OS thread and two connections each; each Task in No Project has a store of its own | `kernel/src/scopes.rs:220-285` ✓ (the loop); `kernel/src/store.rs:355-373` ○ | important | Cloud (many Projects, a pids limit) |
| B4 | The command road has no bound: per-queue channels, calls in flight, subscriptions, the writer's inbox, effects across keys. No liveness from the engine's side | `kernel/src/api.rs:722,816` ✓; `kernel/src/store.rs:366`; `kernel/src/outbox.rs:517-537` ○ | important | Cloud |
| B5 | No request record, no spans, no measures; text logs in a 4 MB rolling file | `engine/src/main.rs:934-959` ○; 357 `tracing` sites, 0 spans ○ | important | Cloud |
| B6 | No backup, no consistent snapshot, no move of a whole Project; `export` is one App's and "not one moment's" | `kernel/src/export.rs:20-25` ○; ADR 0085 decision 11 unbuilt | important | Cloud |
| B7 | A restart cuts every running turn and holds every queue until a Person resumes: each deploy stops every Agent | `apps/agents/engine/src/lib.rs:2594-2604` ✓; `rules/moves.rs:277-283` ✓ | important | Cloud |
| B8 | No profile of modules: the list is made at build time, so a server loads `screen`, keep-awake, the updater, the tailnet door and the Keychain probes | `engine/build.rs:236-243` ✓ | important | Cloud |
| B9 | The updater puts the old copy back after 2 minutes; by then the new one may have migrated stores, which the old one then turns off | `platform/updates/engine/src/guard.rs:12,151`; `kernel/src/store.rs:1087-1099` ~ | important if true: test first | Cloud |
| B10 | A Harness must share the engine's host and home: loopback and a path to `banda`, `dirs::home_dir()`, direct file reads | `apps/agents/engine/src/lib.rs:201-212`; `acp/options.rs:295`; `skills.rs:25-52` ○ | important for a Harness in a box; fine for one engine a tenant | Cloud |
| B11 | Chromium's sandbox is always on and only Ubuntu's AppArmor case is found: a plain container gets "did not start" | `apps/browser/engine/src/chromium.rs:432-436` ○ | important | Cloud |
| B12 | Start, Stop, Test, Install and a port forward go only over main's ssh; a machine joined at its door alone is refused them | `client/desktop/src/hosts.ts:1869-1872`; `client/desktop/src/forward.ts:253` ○ | important | Cloud |
| B13 | The session is tied to axum's WebSocket and refuses a proxy's headers | `kernel/src/api.rs:627-635,468-477` ○ | important | Cloud |
| B14 | Desktop probes run in the engine (`fc-match`, `gsettings`, Hyprland's socket, D-Bus, the Secret Service): each must fail quietly on a server | `platform/theme/src/theme.rs:20-59`; `kernel/src/gh.rs` ○ | unknown: not run | Cloud |

### C. The window does the engine's work (the phone)

| # | Finding | Evidence | Severity | Blocks |
|---|---|---|---|---|
| C1 | A file's bytes, a page and a Visual have only `app://` addresses, which only main answers; the door already serves `/b/{token}` and `/p/{token}` | `client/ui/src/hooks/use-file-url.ts:49-55` ✓; `kernel/src/api.rs:370-374` ✓ | blocker, small to fix | mobile, the web |
| C2 | A setting is written by a CLI child of main, though the engine has the method; so a device with no desktop app writes none and picks no theme | `client/desktop/src/settings.ts:39-50` ✓; `platform/keys/engine/src/lib.rs:526-536` ○ | blocker, small to fix | mobile |
| C3 | Who is told is decided in the page; `notifications` has no engine part; Quiet is the device's storage; the engine's `tell.rs` decides it again for pushes | `platform/notifications/app.toml` ✓; `platform/notifications/pane/src/teller.ts`; `engine/src/tell.rs:57-130` ✓ | blocker | mobile |
| C4 | The engine asks "the window": the latest window to ask holds the road, and a request names no device. `banda act` and a device's tabs reach no browser and no phone | `kernel/src/window.rs:141-146` ✓; `client/web/src/window/asked.ts:29-41` ○ | blocker | mobile, Cloud |
| C5 | Where a Task stands is half the page's: the mark, the look, what the Agent does, stuck and the Later clock, counts and calls, in the DOM kit and the agents Pane | `client/ui/src/status.ts:106-190,236-245,321-382` ✓; `apps/agents/pane/src/list/marks.ts:17-79` ○ | important (ADR 0169, steps 5 and 6) | mobile |
| C6 | Every view is a client's fold: one Task folds 51 fact kinds (886 lines, with `can` written again), the Task list 31, in about 8K lines of pure TypeScript; the sidebar's feed is one React `Watch` for each module, Project and machine | `apps/agents/pane/src/thread/state.ts:238-290`; `list/list.ts:37-71`; `client/web/src/calls/Watches.tsx:44-60` ○ | important for the page as the phone; blocker for a client with no DOM | mobile |
| C7 | Sequences of calls run in a Pane and stop with it: the git button's steps before `git.act`; rewind with files (three calls, two Apps); Files' bulk rename and undo; a file carried between machines; a terminal's follow-up commands | `apps/git/pane/src/chain.ts:72,216-231` ✓ (head); `apps/agents/pane/src/thread/session.ts:805-828`; `apps/files/pane/src/acts.tsx:173-175` ○ | important | mobile |
| C8 | The page stops a terminal's program: it diffs the arrangement and calls `terminal.close`; with no window nothing stops it | `client/web/src/window/let-go.ts:11-26` ✓ | important | Cloud, mobile |
| C9 | The list of machines, its file, the host-key pins and ssh are main's, written again in Rust for the CLI; the page stitches membership across machines | `client/desktop/src/hosts.ts`; `engine/src/there.rs:88-131`; `client/web/src/devices/asking.ts:188` ○ | important (ADR 0164, slices 3 and 4) | mobile |
| C10 | Domain rules live in the DOM kit: `status.ts` (382), `Listed` (35 fields), the fallback-account rule | `client/ui/src/status.ts`; `client/ui/src/pane.ts:357-480`; `client/ui/src/hooks/use-starts-on.ts:69-92` ○ | blocker only for a client with no DOM | mobile (native) |
| C11 | Push is Web Push alone, and goes to every device | `platform/devices/engine/src/push.rs:47-60`; `lib.rs:641-657` ○ | important | mobile (a native shell) |
| C12 | Actions are closures of the page; what may be done to an Item is worked out there | `client/web/src/window/actions.ts` (952 lines, 33 closures); `apps/agents/pane/src/list/items.ts` ○ | important | mobile |
| C13 | The Tiling's model is still partly written twice: 20 moves by key in TypeScript | `client/web/src/tiling/model.ts:562-1109` ○ (#1799) | minor | – |

### D. Contracts and the protocol

| # | Finding | Evidence | Severity | Blocks |
|---|---|---|---|---|
| D1 | A Task opens as one frame with no page; one tool's output may be 4 MiB; the Task list has no page and no read of one row | `apps/agents/engine/src/store.rs:2223-2229` ✓; `lib.rs:1509-1548`; `transcript/output.rs:9` ○ | blocker | mobile |
| D2 | Facts have no declared contract: kind is a `String`, payload a `Value`, version always 1, no upcaster; hearers index payloads by string | `kernel/src/events.rs:11-30` ✓; `apps/pulls/engine/src/heard.rs:148-196` ○ | important | mobile (an older client), App API, auth |
| D3 | Versions are negotiated in name only; the contract check compares one commit back, methods only | `kernel/src/devices.rs:89-92` ✓; `kernel/src/api.rs:584` ✓; `kernel/src/lib.rs:198` ✓; `scripts/contract.mjs` ○ | important | mobile, Cloud |
| D4 | Pieces of a reply are durable facts in a log that refuses any trim; coming back after hours hears every one | `apps/agents/engine/src/transcript.rs:39,985-992` ✓; `kernel/src/store.rs:73-76` ✓ | important | mobile, Cloud (disk) |
| D5 | Bytes go up as base64 inside JSON frames | `apps/agents/engine/src/lib.rs:690-695` ○ | important | mobile |
| D6 | The App API is called frozen while ADRs 0126, 0147 and 0148 are "proposed"; its data interface is raw SQLite SQL; the worker is handed a host path; `[mcp] command` starts any program | `docs/adr/README.md:122,124,125` ✓; `platform/apps/engine/src/folder.rs:45-76` ✓ (the manifest); the worker's lines ○ | blocker for Apps from elsewhere | App API |
| D7 | `sdk/contract/src` uses the DOM in about 14 places (WebCrypto, storage) | `sdk/contract/src/door.ts:166-174,294,413`; `visual.ts:181` ○ | minor; blocker only for a client with no DOM | mobile (native) |
| D8 | Nine private `World` test kits call the kernel in process with a `Participant` handed in, past tokens and the door; none can aim at an engine elsewhere; there is no conformance suite | `apps/agents/engine/tests/agents.rs:142,240` ○ | important | mobile, Cloud |

### E. Structure and the checks

| # | Finding | Evidence | Severity | Blocks |
|---|---|---|---|---|
| E1 | The module interface nearly doubled in a month; 8 methods of `ModuleProject` and the whole worker-lease API have no caller | §2.5; no `lease`, `renew` or `enqueue_for_worker` outside the kernel ✓ | important | App API |
| E2 | `apps/agents`: three files everything passes through. `store.rs` calls rules upward; `lib.rs` names 45 of 51 files and took 112 commits in 30 days; 36 of 51 files form one cycle | `apps/agents/engine/src/store.rs:1111,2346,2412,3129,3288` ✓; the rest ○ | important | the pace of every step in agents |
| E3 | The engine crate holds features: the fence's policy, the Task move's saga with 16 method names as strings | `engine/src/fence.rs:191-891`; `engine/src/reach.rs:317-474` ○ | important | Cloud (a server profile) |
| E4 | The kernel crate carries host utilities and through them zbus, reqwest, notify and sysinfo: `gh`, `https`, `watching`, `host/` | `kernel/src/gh.rs` and the others ○ | minor | – |
| E5 | `main` is not reliably checked: over 52 hours 73 of 162 pushes had their run cancelled, 18 of 89 that ran were red; about eight window tests fail again and again, on unrelated PRs too, with no issue | `.github/workflows/ci.yml:28-33` ✓ (one group for `main`); `client/desktop/e2e/keys.spec.ts:331`, `remote-move.spec.ts:165`, `tray.spec.ts:62`, `door.spec.ts:279`, `window.spec.ts:8131` ○ | important | the plan itself |
| E6 | "The lists only fall" is words: `ON_THE_HOST` 9 → 31 places over 17 commits; `HOSTS_FOR_APPS` 5 → 10; `CORE_CONSTANTS` 0 → 9 | `platform/environments/tests/architecture.rs:30` ✓; `client/web/src/architecture.test.ts:2088,1912` ○ | important | the plan itself |
| E7 | The process check counts constructors, not the places that start one: `bookkeeping()` is one listed place started from about eight files | `platform/environments/tests/architecture.rs:20` ✓; `platform/git-cli/src/lib.rs:321` ○ | minor | – |
| E8 | Harness knowledge is spread over about 12 files of `platform/harnesses` outside `kinds.rs`, and the crate uses the home folder as its database | `platform/harnesses/engine/src/cli.rs:209-211`; `limits/claude.rs:216-231` ○ | important | Cloud, auth |
| E9 | `banda-look` is three things: the resolver, the settings-file framework and the key model; 11 crates depend on it | `platform/look/engine/src/lib.rs:70-115` ○ | minor | – |
| E10 | "An Agent on a tab" has two owners, main and the engine, with no shared cases | `apps/browser/engine/src/site.rs:1-5`; `apps/browser/desktop/src/drive.ts:313-360` ○ | important | auth |

### 3.1 Against the vision of 2026-11-06

| The vision's item | Now | Evidence |
|---|---|---|
| A3 receipts, A4 the authorizer, A5 durable cursors, A6 collection and leases, A7 the Environment port, A8 order in a queue | **closed** | `kernel/src/store.rs`, `tables.rs`, `cursors.rs`, `outbox.rs`, `api.rs:800-837` |
| D4 an App turned off in one Project; S3 the machine's service; passes hashed and ending; H3 the door | **closed** | `kernel/src/store.rs:185-207`; `engine/src/service.rs`; `kernel/src/passes.rs`; `kernel/src/devices.rs` |
| T1 one Tiling model in Rust, as wasm in clients | **closed**, but for 20 moves by key (C13) | `platform/tiling`; `client/web/src/tiling/engine.ts` |
| E1 `platform/bytes`; E8 seen on the Task's machine (ADR 0096); W1 the page without Electron; I7 the machine's own Chromium | **closed** in the engine; the page's addresses are not (C1) | `platform/bytes`; `client/web/src/boot/browser.ts` |
| #17 `Shell.tsx` a god function (B4) | **closed**: 1,562 → 378 lines, under a ceiling | `client/web/src/architecture.test.ts:752` |
| H1 a range of versions | **half**: the door has the shape, nothing uses it (D3) | |
| E4 settings through the API | **half**: the engine has the method; the window does not use it (C2) | |
| #13 the client folds the Task's log again | **open**, and larger: 30 → 51 kinds (C6) | |
| A1 the Project list as commands with receipts | **open** (A12) | |
| E3 the device road (#5) | **open** (C4) | |
| A9 the host API as data (#11) | **open**; the 14-hook trait is 25 (**worse**) | §2.5 |
| B7 `facts!`, published facts | **open** (D2) | |
| B12 pieces of a reply leave the durable log (#21) | **open** (D4) | |
| E9 who is told, decided on the host | **open** (C3) | |
| E10 the commit run on the host (#16) | **half** (C7) | |
| B14 one access rule | **open**: the rule sits in seven places (A2) | `kernel/src/scopes.rs:340-385`, `router.rs:102-143`, `module.rs:459-484`, `project.rs:1171-1226` ○ |
| F0 the socket takes only passes and device signatures | **not built**; the fence is off (ADR 0115) | A13, A14 |
| The target tree: the engine crate is composition, the CLI and `mcp` | **worse**: 2,447 → 17,643 lines (E3) | |
| #22 the protocol's version copied by hand | **closed** as a copy (generated); open as a meaning (D3) | |

## 4. Verdicts on depth

By Ousterhout's measure: the width of the interface a caller must know,
against what is hidden behind it. **Deep**: leave it. **Mixed**: one deep
part and one that is not; the step named cuts them. **Shallow**: fold it or
give it something to hide. **Misplaced**: deep, in the wrong part.

### 4.1 The kernel

| Part | Interface | What it hides | Verdict |
|---|---|---|---|
| The write path: `store.rs`, receipts, `Tx` | `call.command(…)`, `tx.emit`, `tx.enqueue` | one writer thread, the receipt before the run, a resend that waits or answers again, `conflict`, only final refusals kept, `may_have_run`, publish in commit order, 30 days' collection | **deep**: the best in the base |
| The outbox: `outbox.rs` | `tx.enqueue` + `Module::run` → 4 outcomes | ownership by boot, order by key, backoff, done-with-write tried until it commits | **deep**, little used (2 modules); its lease half has no user |
| Durable listeners: `cursors.rs` | `listen`, `hears` | a kept cursor, pages of 500, lag falls back to the log | **deep** |
| The tables authorizer: `tables.rs` | none for an author | SQLite's authorizer for each module, at run time | **deep** |
| `methods!` | one line a method | the right, the kind, the typed decode, dispatch, the tool list, the TypeScript type | **deep** |
| Passes: `passes.rs` | `issue`, `named`, `revoke` | hashing, terms, audience, renewal | **deep** |
| The door: `devices.rs` | `trait Devices`, 6 methods | the challenge, pairing, removal that ends sessions | **mostly deep** |
| The router: `router.rs`, `scopes.rs` | `Kernel::answer`, `stream`, `queue` | placing a method in a scope, the wall, queues, the lock of a move, a Copy's scope | **mostly deep**; one 120-line function carries six concerns in a row |
| The session: `api.rs` | `router()`, `session()` | frames, queues, subscriptions, one piece in flight | **mostly deep**; welded to one transport (B13) |
| `trait Module` | 25 methods | lifecycle, effects, moving, trust, reach, restart | **mixed**: a module implements 9 at the median; 10 methods have two implementors or fewer |
| `ModuleProject` | 46 methods | the store, the folder, Copies, passes, the window, the environment, other Projects | **mixed to shallow**: a facade grown by "what agents needed next"; 8 unused |
| `Call` | 12 fields | who asks, from where, in which Copy, which receipt | **mixed**: who (the principal) and where (the scope) are one struct |
| Access: `access.rs` + its callers | `decide` 4 arguments, `Caller` 8 fields | one owner check, the trust rule | **shallow for what comes**: 195 lines, and the real rule sits in seven places (A2) |
| The kernel's `projects.*` | 18 methods | the list, folders, trust, signs, Copies | **mixed**: domain code in the kernel that does not use the kernel's own write path (A12) |
| The window's road: `window.rs` | `ask`, `requests` | a time limit, a queue of 64 | **shallow, and the wrong shape** for many devices (C4) |
| `gh.rs`, `https.rs`, `watching.rs`, `host/`, `pty.rs` | about 40 functions | the system's quirks | **deep each, misplaced** (E4) |

### 4.2 The engine crate

| Part | Verdict | Why |
|---|---|---|
| The composition: `serve.rs`, `apps.rs`, `build.rs`, `places.rs`, `run.rs` | **mostly deep** | `Places` moves every folder by five variables: the seam a container needs is there. `HostContext`'s 14 fields are the sign of features leaking up |
| The CLI: `main.rs`, `client.rs`, 15 command files | **deep** | a client of the same API; `main.rs` (1,682) is large by count only |
| The service: `service.rs`, `service/` | **deep, desktop only** | not needed in a container |
| `fence.rs`, `reach.rs`, `there.rs`, `tell.rs`, `children.rs`, `moving.rs` | **misplaced** | policy and sagas in the composition root (E3) |
| `page.rs`, `mcp.rs` | **deep** | the page at the door; a thin pipe |

### 4.3 The Apps

| App | Engine | Pane | Note |
|---|---|---|---|
| agents | **mixed**. Deep: `rules/moves.rs` + `writer.rs`, `acp/` (3,934 lines behind Banda's own words), `questions.rs`, `standing.rs`, `waits.rs`, `doing.rs`, `transcript.rs`. Shallow: `store.rs`. A hub: `lib.rs`, `effects.rs` (21 files named) | **deep and written twice**: `thread/state.ts` + `facts.ts` are well made and hold what the engine's view holds. `session.ts` is a 600-line hook where sequences leak in | E2, C6 |
| git | **deep** | **mixed**: the button's rule, the chain, the patch read into hunks | C7 |
| files | **deep**, wide (27 methods, none a pass-through) | **mixed, well factored**: 25 pure modules; `FolderView` is one function of 1,117 lines | |
| pulls | **deep**, the narrowest (8 methods) | **thin, as it should be** | the model of an App |
| terminal | **deep** | **mostly presentation**; `Screen` is one function of 638 lines | |
| browser | **mixed**: deep for a machine's tab, a pass-on for a window's tab | **mixed**: two Panes in one file | E10 |
| clock | none | thin | |

No App here is built on App API 1: each implements the kernel's `Module`.

### 4.4 The platform

| Part | Verdict | Why |
|---|---|---|
| `tiling` | **deep** | a pure leaf, in the engine and, as wasm, in the page |
| `workspaces` | **mostly deep** | 26 commands of one family, one handler shape; each device has its arrangement already |
| `bytes` | **deep** | one method, 791 lines behind it |
| `environments` | **deep** | a port with a check; the seam Cloud needs |
| `fence` | **deep** | off by default (ADR 0115) |
| `git-cli` | **deep** | 12 public items over 879 lines |
| `settings` | **deep, with too many doors** | one writer; reached by a CLI child, by `keys.settings_*` and from inside the engine |
| `sharing` | **deep** | the one part that sends through the outbox: the model for the rest |
| `machines`, `problems`, `skill`, `theme` | **deep enough** | small, one purpose each |
| `screen` | **deep, desktop only** | must not load where there is no screen (B8) |
| `devices` | **mostly deep**, a god file | pairing, the network, push and the served door in one `lib.rs` |
| `apps` | **mostly deep** | the App API (D6) |
| `harnesses` | **mostly deep, too wide, leaking inward** | it hides the vendors' mess from agents well; inside, Harness kinds are spread and the home is its database (E8) |
| `look` | **mixed** | 3 methods outside, 227 public items inside: three things in one crate (E9) |
| `keys` | **mixed** | three things under one name: keys, the settings door, the road for `act` |
| `updates` | **mixed** | the guard and `restart.rs` are deep and pure; `lib.rs` mixes feed, state and switches |
| `notifications` | **shallow: no engine part** | all its rule is in the client (C3) |

### 4.5 The client

| Part | Verdict | Why |
|---|---|---|
| `client/core`: `hosts.ts`, `queue.ts`, `route.ts`, `cache.ts` | **deep** | the machines and none of the domain; no DOM, held by a lint and a test |
| `client/core/src/device.ts` | **wide by nature** | the port; 8 of its `hosts` methods are ssh's: the desktop leaks into it |
| `client/web/src/sidebar/` | **deep** | 9,001 lines behind 17 exports and one door, held by a test |
| `client/web/src/window/` | **mostly deep** | the root fell from 1,401 to 379 lines under a ceiling; `actions.ts` is 33 closures |
| `client/web/src/tiling/` | **mixed** | no door (22 of 44 files imported from outside) and the rest of a second model |
| `client/web/src/calls/` | **shallow as a module** | a shelf of small files; its stores are the client's fold |
| `client/web/src/settings/` | **mixed** | rows from schemas are deep; `MachinesSettings.tsx` holds a workflow |
| `client/web/src/menu/`, `boot/` | **mostly deep**, **deep** | `menuOf` is pure; one object satisfies the device port |
| `client/ui`: the shadcn kit, Banda's components | **leave alone** | the kit, and drawing |
| `client/ui`: `status.ts`, `lib/mark-state.ts`, `lib/later.ts`, `lib/keys.ts`, `Listed` | **deep, misplaced** | rules with no DOM in the DOM kit (C10) |
| `client/ui`: `pane.ts`, `module.ts`, `slots.ts` | **wide** | the page's whole API for Apps |
| `client/desktop`: `os-window/`, `program.ts`, `editors.ts`, `forward.ts`, `closing.ts`, `bridge.ts` + the preload | **deep** | native by nature; the bridge's table is written once |
| `client/desktop/src/hosts.ts` | **mixed**: a god file with one deep part | the link's supervision is deep and the device's; the list and the operations are leaving (ADR 0164) |
| `client/desktop/src/settings.ts`, `machines.ts` | **pass-through** | a process for each change; a line for each call |
| `apps/browser/desktop`, `platform/updates/desktop`, `platform/notifications/desktop` | **deep** | nothing else could hold a WebContentsView; updates decides nothing |
| `apps/agents/desktop` | **shallow, removable** | wraps a Visual the engine could serve whole |
| `sdk/contract/src/engine.ts` | **deep** | four verbs, reconnect, resends that are safe |
| `client/ghostty` | **deep** | one export, one importer, vendored |

## 5. The target

### 5.1 The processes

```mermaid
flowchart TB
  subgraph Cloud["Banda Cloud: many tenants, a convenience, never needed"]
    auth["auth: OIDC, auth.banda.so"]
    dir["api: the Person's machines, a pairing a device approves"]
    relay["relay: ciphertext"]
    push["push gateway: APNs, FCM, sealed"]
    backup["backups: sealed artefacts"]
  end

  subgraph Hosted["A machine in Banda Cloud: one container or VM for each Person or team"]
    e2["banda serve --profile server<br/>the same kernel, platform and Apps<br/>no screen, no updater, no keep-awake"]
    h2["Harnesses, each in its Environment"]
    e2 --- h2
  end

  subgraph Company["A company's computer: a machine for each Person, one for the team"]
    front["one address"]
    ep["a Person's engine, as their OS user<br/>their Projects, their sign-ins"]
    et["the team's engine, as the team's OS user<br/>shared Projects, members and roles"]
    front --> ep & et
  end

  subgraph Own["The Person's own machine: a laptop, arc"]
    e1["banda serve"]
    h1["Harnesses"]
    e1 --- h1
  end

  subgraph Clients["Clients: they show and ask, and decide nothing"]
    desk["desktop: Electron main = the window and the device's port"]
    web["a browser tab: the page from a door"]
    phone["the phone: a native shell, and a Pane is a page in it"]
    cli["banda call / follow / mcp"]
  end

  Clients -- "one road: the door, by the device's own key" --> e1
  Clients -- "the same road" --> e2
  Clients -- "the same road" --> front
  e1 <-. "a Task's move, a guest at the door" .-> e2
  dir -. "finds a door; never opens an engine" .-> Clients
  e2 -- "sealed push, sealed backup" --> push
  e1 -. "the same, if the Person wants" .-> push
```

- **An engine is a wall, and a tenant is an engine.** Banda Cloud is many
  tenants in its control plane and one engine for each Person or team. A
  company's computer is the same shape, run by the company: a machine for
  each Person and one for the team (§5.5). The kernel learns no tenant.
  This is ADR 0081, decision 10, and ADR 0101 as they stand.
- **A team is members in the team's machine.** Several Persons work in
  one Project there, on a company's computer or in Banda Cloud. That is
  authorization inside one engine's access path (§5.4).
- **The engine is whole with no client.** Everything a window does today
  that outlasts a glance (who is told, what stops, what a setting is, which
  machines are the Person's) is the engine's, and each client reaches it by
  the same method (principle 4, the six rules of [the window](../window.md)).
- **One road in.** The door, by the device's key, on any pipe. The owner's
  secret stays for the programs on the machine and never reaches a page.

### 5.2 Where state lives

| State | Lives | Changes from today |
|---|---|---|
| A Project's work: Tasks, entries, Questions, facts, receipts, the outbox | the Project's SQLite, on its machine | pieces of a reply leave the log (P4-6); every record says where it came from (P3-3) |
| **A Project's members and their roles** | the Project's SQLite, a kernel table, with facts in its log: it is audited, followed, and moves with the Project | new (P3-10) |
| **A Person's marks on a Task**: seen, archived, Later, cleared | the Project's SQLite, by (Task, Person) | today one column each (P3-8) |
| Which Persons a machine lets in, and by what proof; passes; Harness Accounts and whose they are | the machine's store and `passes.sqlite3` | the owner today; a table tomorrow (P3-9, P3-11) |
| The Person's machines and devices | the network's log, on every machine (ADR 0164) | the window reads it; `hosts.toml` keeps ssh settings alone (P1-4) |
| Settings a machine has (Harnesses, its name, sharing) | files on that machine, through its engine | as today |
| Settings that are the Person's (keys, the sidebar, Quiet, who is told) | the machine's files, one copy on each (ADR 0101) | Quiet moves from the device's storage to them (P1-6) |
| Settings a device has (how this screen looks, `mod`) | the device; the engine serves the look for a device with no files, **for that device** | `look.read` takes the device (P2-13) |
| The arrangement of Panes | the machine's store, for each device | as today |
| The directory of a team, SSO, billing | Banda Cloud or the company's identity provider, never the engine | new, outside this repository's refactoring |

### 5.3 The protocol

The frames stay: one socket, JSON, four kinds of message. What changes:

| Need | Target | Step |
|---|---|---|
| A client older than the engine | A range at the API as at the door; the contract check compares with the oldest client still supported, facts included; `PROTOCOL` moves by a written rule | P4-3 |
| Facts a client and an App may rely on | One `facts!` table for each module: kind, version, typed payload, published or its own. Nothing is emitted past it | P4-4 |
| A long Task on a weak link | The latest N entries with `at`, `earlier` by a cursor, a tool's output by reference | P4-1 |
| Bytes | `/b/<token>` down, an upload route up; never base64 in a frame; a token bound to the session that asked | P4-2, P3-6 |
| A reply as it is written | A stream with flow control; one fact when an item is whole | P4-6, needs an ADR |
| Coming back after hours | `resync` when `after` is too far behind: read the view again | P4-7 |
| A dead phone | The engine pings, and ends a session that does not answer; bounds on frames, calls in flight and queues | P2-4 |
| What the engine asks of a device | `device.request{cap, params, within}` to one device, or to where the Person is; no single holder | P1-7 |
| Thin views | A fact of the Task list carries the row whole; one inbox read for a machine; `can` for an Item | P4-5, P1-11 |
| Who am I here | `welcome` says the participant and what the session may do | P3-10 |

Not in the target: a second protocol (REST, gRPC), a second socket, or a
query language. A batched `events` frame and compression come only after a
measurement with a real recording (P4-8).

### 5.4 The model of access

**Where it lives.** In the kernel, in one function, as ADR 0001 decision
9 binds: the engine checks rights itself; an identity provider only says
who someone is.

```
Identity (a port)    who is this connection?   → a Caller, with when it ends
   adapters: the owner's secret (programs on the machine) · a device's key (the door)
             an invitation for a Person (P3-11) · a pass (an Agent, an App)
             a guest machine (a move) · OIDC, Banda Cloud's or a company's (later, P3-15)
Access (the kernel)  what may this Caller do here?   one function, one caller of it
Module               names the Right its method needs; never asks what kind the caller is
```

**The principals**, grown from the types there are:

| Who | Today | Target |
|---|---|---|
| A Person | `Participant::Person(PersonId)`, the machine's owner or nobody | the same type; **one PersonId across the Person's machines** (ADR 0164, decision 2, not built); others by an identity the machine keeps |
| An Agent | `Participant::Agent(AgentId)` under a pass walled to its Project | the same; the pass also names **the Person its Task works for**, and an Agent never has more than that Person |
| A device | a key at the door; acts as the owner | **how a Person came in**, not a principal: recorded on every act |
| An App that acts as itself | named in the glossary, not in the type | a third kind of `Participant`, when the first needs it |
| Banda's own work (a background reader, a carried command) | signed as the owner | a fourth kind, so the record is true |
| A machine as a guest | `Caller.guest: bool` | one value of "within", not a flag |

**The session**: `Caller` regrouped, with no new behaviour, into `who` (the
participant), `via` (the owner's secret; a device; a pass with its Task,
what runs it and its Copy; a guest machine) and `within` (anywhere; one
Project; the Projects a lookup allows). A member's session is then the
same shape as a guest's.

**Roles** are sets of the six rights there are, in one table in
`access.rs`:

| Role | Read | Write | Decide | Manage | Run | Trust |
|---|---|---|---|---|---|---|
| owner | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| admin | ✓ | ✓ | ✓ | ✓ | | |
| member | ✓ | ✓ | ✓ | | | |
| viewer | ✓ | | | | | |

```rust
pub struct Standing { pub role: Option<Role>, pub trusted: bool }
pub fn decide(who: &Participant, right: Right, standing: &Standing) -> Result<(), Refusal>
// the kernel's one caller of it:
async fn allowed(&self, caller: &Caller, right: Right, scope: &Project) -> Result<(), Refusal>
```

The first PR fills `role` with `owner` for the machine's owner and with
nothing for anyone else: today's behaviour, and thirteen call sites become
one.

**What a role honestly means, while Agents run as the machine's OS user.**
`Write` lets a Person send words to an Agent, and an Agent has a shell. So
on a machine where every Harness runs as one OS user, in one home, with one
set of sign-ins (A5, A11, A14), **a member is trusted as someone given a
shell there**: their Agent can read another Project's files and spend
another's subscription. Until a Person's programs run apart (an
Environment for each Person or Project: an OS user or a box, behind the
port that is already there), the only role that is safely less than "works
as this machine's owner" is **viewer**, and a viewer is safe only once
reading a path is a rule (P3-6). The members ADR must say this in its
first paragraph, and the window must say it where a member is added.

Roma's choice of 2026-12-07 makes this true and harmless where people
work together: a shared Project lives in a machine whose OS user is the
team's (§5.5), so "works as this machine's owner" gives a member the
team's files and the company's sign-ins, and nothing of another Person's.
All four roles can be offered there. In a Person's own machine, only
viewer is offered to anyone else.

**What is for a Project, a machine, a tenant.**

| For | What | Kept |
|---|---|---|
| A Project | its members and roles; its trust; who did each act | the Project's SQLite and log; the owner in `project.json` |
| A machine | which Persons it lets in and by what proof; whose each Harness Account is; where programs run; the passes | the machine's store, `passes.sqlite3`, the network's log |
| A tenant (a team, a company) | the directory, SSO, groups, billing | not in the engine. The engine sees an OIDC subject and groups, and maps them to PersonIds and roles it keeps itself. "A cloud token never opens an engine" (ADR 0081, decision 3) stands |

**ADRs the members ADR must name**: 0001 (decision 8), 0164 (decisions 2
and 4, and its open point on the owner a machine minted), 0124 (decision
6) and 0152 (pairing gives all the Person has), 0162 (an Agent's `Manage`,
which gains "and never more than its Person's role"), 0083 (decisions 3
and 6), 0166 (decision 3), 0096 (seen and archive, which become a
Person's), and 0040 and 0167 if Accounts ever have an owner.

### 5.5 A company's computer: a machine for each Person, and one for the team

Roma, 2026-12-07. The first case to build beyond one Person is not Banda
Cloud but a company's own computer. All its work and data stay there. Its
people reach it from their own computers and phones, each of which may
run Banda too. They work in the same Projects from the first day, and
they come in with no service of ours. Banda Cloud's auth service, with
people, organisations and rights, comes later, and nothing here builds
it.

There are two ways to put many Persons on one computer, and they answer
different needs:

| | An engine for each Person | One engine for all |
|---|---|---|
| The wall between people | the OS user's, held by the operating system | our code: rights in the kernel, and an Environment for each Person |
| A Harness Account, the GitHub token, ssh, settings, a terminal | each Person's own, with no line of code | one for all, until the 11 modules of the machine's scope keep them by Person (A4, A5, A11) |
| Two people in one Project | no | yes |
| What it asks | phase 2, and five steps of phase 2b | phase 3b, P2-10 and the machine's state by Person: the largest work in this plan, in the kernel |
| Its risk | more processes; an engine's memory is not measured | whoever opens a terminal is the engine's OS user, and reads everyone's work (A14) |

**Chosen: both, each for what it is good at.**

```mermaid
flowchart LR
  subgraph box["A company's computer"]
    front["one address"]
    a["a Person's machine<br/>their OS user, their Projects,<br/>their sign-ins"]
    b["another Person's machine"]
    t["the team's machine<br/>the team's OS user, shared Projects,<br/>members and roles,<br/>the company's sign-ins and models"]
    front --> a & b & t
  end
  la["a Person's laptop and phone,<br/>with Banda of their own"] --> front
```

- **A Person's machine there** is `banda serve` as that Person's OS user.
  It is the shape the engine has already: a service of the user's
  systemd, from boot with linger on (`engine/src/service.rs:7-10` ✓),
  with its state in that user's home. Findings A1 to A14 do not bite
  there, as the Person is the machine's owner. It is what a host in
  Banda Cloud is (ADR 0081, decision 10), run by the company itself
  (principle 6).
- **The team's machine** is the same program as an OS user that is the
  team's and no Person's. It holds the Projects people share, their
  members and roles (phase 3b), and the sign-ins that are the company's:
  its models' address, a Harness Account of the company, a token for its
  repositories. A member who writes to an Agent there works as that OS
  user (§5.4), and nothing personal is in its reach.
- **What a Person sees** is one address, and two machines beside their
  laptop: their own there, and the team's. The window merges machines
  into one list already (ADR 0101; `client/core`'s router).
- **Principle 5** says "a company is one more machine in the network".
  It becomes a few machines on one computer, and the order among people
  still comes from access rights, in the team's.

**What a computer of many machines asks** (phase 2b). None of it is in
the kernel.

- One address in front of many doors. A door asks for one fixed port for
  each channel and takes any other when it is taken, and it is served on
  the tailnet's 443, which a computer has once
  (`engine/src/places.rs:115-138` ✓). So the second engine on a computer
  has a door no invitation names. With iroh as the route (ADR 0081,
  decision 4, not built) a machine is dialled by its host key, which each
  engine has of its own: a front may then not be needed at all. A spike
  of the `cloud` track answers that before P2-15 is built.
- Adding a Person or a team: the OS user, the engine's unit, its door's
  name, its limits, the first invitation.
- One program for every engine, updated once, and each engine restarted
  by its drain (P2-8), not by the updater's own move.
- Limits for each machine, which the operating system holds (a systemd
  slice: memory, CPU, tasks), and a list the company's admin reads.
- What an admin sets once for every machine there: Harness entries and
  the models' address.

**What "together from the first day" asks** (phase 3b, now on the main
line).

- **A device let in is a Person, not the owner.** Today
  `devices.invite` takes nothing and names nobody
  (`platform/devices/engine/src/lib.rs:1506` ✓), and the device it pairs
  acts as the machine's owner (A3). In the team's machine an invitation
  names a Person and a role, and the device acts as that Person.
- **Coming in needs no account, and no tailnet.** "An invitation at the
  door" is one adapter of the Identity port (§5.4), built on the pairing
  there is (ADR 0152). People who are no developers do not set up a
  tailnet (Roma, 2026-12-08), so a company's computer is reached by
  ADR 0081's `relay` route: the invitation carries the machine's key and
  the app dials it through a relay, Banda Cloud's or the company's own.
  That is the first thing the `cloud` track builds, before any account. OIDC, Banda Cloud's or a company's own, is a later adapter
  of the same port (P3-15), and changes nothing in the kernel's access.
- **A shared Task says who.** Each message carries the Person who wrote
  it; a Question is asked of the Person the turn works for; who is told
  is decided for each Person (P1-6); a Person's marks on a Task are
  theirs (P3-8).
- **Formats kept on disk are decided sooner.** Members (P3-10), marks by
  Person (P3-8) and where a record came from (P3-3) are written before
  the first team uses them. The ADR comes first, and the first team runs
  them in the team's machine alone, where a mistake costs one machine's
  migration.

**Not tried.** Several engines under several OS users on one computer:
an engine's memory, the ports, a unit for a user who never logs in.
P2-14 is that trial, and it comes first.

### 5.6 The phone: a native shell, and a Pane is a page in it

Roma, 2026-12-07. The phone's app is React Native. Navigation and the
message's input are native, the list of Tasks perhaps later; a Task and
every App's Pane are the page, in a WebView. It is built in three
stages: the shell, the input, the list.

**The shell is to the phone what Electron main is to the desktop**: the
window, and the device's port. It decides nothing. So what phase 1
closes in main (bytes, settings, who is told, the device road, where a
Task stands) is exactly what keeps the shell thin, and the check that
holds main's bridge (§7, check 7) holds the shell's.

| What | Where | Why |
|---|---|---|
| Sign-in and pairing, the list of machines, navigation and its gestures, push, sharing in, the camera, voice | native | a device's nature |
| The message's input | native, in stage 2 | the keyboard is where a WebView is worst |
| A Task, a terminal, any App's Pane | the page, in a WebView | Hermes runs no WebAssembly and ghostty needs a canvas (ADR 0089's finding, which still holds); the composer is 4,033 lines and a Task's fold 886, and neither is written twice |
| The list of Tasks | the page first; native in stage 3 | a native list carries no rule only once the engine sends a row whole (P4-5) and says where a Task stands (P1-9) |

Four rules of its design:

1. **One device key, in the phone's keystore.** The page's device port
   has two adapters today, the desktop's and the browser's
   (`client/web/src/boot/desktop.ts`, `browser.ts` ✓ that they exist);
   the shell is a third (P4-10). The page asks the shell to sign, and
   pairs nothing itself. The browser's adapter keeps its key in
   IndexedDB ○, which iOS may empty: a phone that pairs by a page loses
   its pairing (#2241).
2. **One page, kept warm.** The shell tells it which Pane to show; it is
   not a WebView for each screen, each with its own socket and cache.
3. **The page ships in the app**, as it does in the desktop's. One phone
   reaches several machines of several versions, so the phone needs the
   range of P4-3 as the desktop does. An engine still serves its own
   page to a browser (`engine/src/page.rs` ✓).
4. **A native part speaks to the page first, not to the engine.** In
   stages 1 and 2 the shell holds no line of the protocol: the native
   input drives the page's composer over the bridge (P4-12). Only the
   native list needs the contract's client in Hermes.

| Stage | What is native | What it needs |
|---|---|---|
| 1. The shell | pairing by the keystore's key, machines, navigation, push, sharing in. The page whole, in its phone form (`client/web/src/phone/`, 208 lines ✓; ADR 0089, decision 8) | P1-1, P1-3, P1-4, P1-6, P1-7, P1-9, P4-1, P4-2, P2-4; then P4-10 and P4-11 |
| 2. The input | the message's input, attachments from the phone's pickers, voice | P4-12 |
| 3. The list | the list of Tasks; a Task opens with the system's own transition | P4-5, P4-13, P4-14. The Mark is 2,091 lines of drawing and 554 of rhythm ○: a plain mark first |

What the contract's client lacks in Hermes ✓: WebCrypto's Ed25519 and
HMAC (`sdk/contract/src/door.ts:166-174,352-374`), and a storage that
answers at once (`client/core/src/queue.ts:196-202`). Drafts are in the
device's `localStorage` (`apps/agents/pane/src/composer/drafts.ts` ✓ that
it is there) and stay the device's, behind the storage port.

It needs one ADR, "The phone is a native shell, and a Pane is a page in
it", which amends ADR 0089 (it deferred "the native phone app") and the
vision's decision 15 (a PWA first). The app itself, its stores and the
Apple account are not refactoring and are outside this plan.

**Not tried.** `@banda/core` under Hermes; a long Task in a WebView on a
phone; the keyboard beside a WebView.

## 6. The plan

Each step is one PR unless it says "several". **Size**: S a day, M two or
three, L a week. Every step keeps `scripts/check.sh` green, moves code
rather than rewriting it where it can, and lands with the check that keeps
it. Steps that carry out a standing ADR need no new one.

### Phase 0. Ground: checks that hold, and a `main` that is checked

No behaviour changes. Every step is independent of the others, and all can
run at once.

| ID | What changes | Files | It removes | Check that holds it | Size |
|---|---|---|---|---|---|
| P0-1 | Every push to `main` is checked: a group for each commit on `main`, so a new merge cancels no run | `.github/workflows/ci.yml:28-33` | E5 | the workflow | S |
| P0-2 | The eight window tests that fail again and again each get an issue and a quarantine list that only falls | `client/desktop/e2e/*`, `playwright.config.ts` | E5 | the list's length | S |
| P0-3 | The workspace is built once in a run and handed to the jobs | `scripts/check.sh:132`, `.github/workflows/ci.yml` | 11 builds a run | CI's own time | M |
| P0-4 | "The lists only fall" becomes a check: a script compares each named list with the merge base and refuses a rise without a `List-Raise:` trailer, as `Contract-Break:` works | `scripts/`, `scripts/check.sh` | E6 | itself | S |
| P0-5 | Six ratchets in Rust, each with today's list and a reason an entry (§7, checks 1 to 6): file writes outside a module's own data; unbounded channels; `$HOME` outside the places port; connections out; Harness names outside the adapters; the width of `Module`, `ModuleProject` and `Call` | `kernel/tests/architecture.rs`, `platform/environments/tests/architecture.rs` | "no ratchet" on five borders a server needs | themselves | M, 2 PRs |
| P0-6 | Five ratchets in TypeScript (§7, checks 7 to 11): the bridge's leaves; files that fold facts, each with a parity test or marked; file size; one walk over every Pane's imports, the platform's three too; the contract's client needs no DOM | `client/web/src/architecture.test.ts`, `client/desktop/src/architecture.test.ts`, `eslint.config.js`, `client/ui/src/testing/architecture.ts` | the same, on the client | themselves | M, 2 PRs |
| P0-7 | The access table is a file: `method → right, does, kind, tool, pass, guest`, 300 rows, generated and committed; a test rewrites it and fails once, as `migrations.in` does. Beside it, a matrix test: each kind of caller against each right | `engine/src/apps.rs` (tests), `sdk/contract/src/generated/` | no reviewer can read who may do what | the golden | S-M |
| P0-8 | The process check counts the places that start a program, not the constructors | `platform/environments/tests/architecture.rs:20` | E7 | itself | S |
| P0-9 | The documents say what is: `docs/architecture.md:226` names the right file; `:87` loses the seen marks; the App API's status is said once (§9.2, question 10) | docs | three false lines | none | S |

### Phase 1. The engine works alone

The window's second doors close. After it, a browser tab at a door does
everything the desktop does but what is a desktop's by nature, and a
server with no window decides everything it must. Carries out ADR 0127,
0124, 0164, 0169 and 0056 decision 1.

| ID | What changes | Files | It removes | New ADR | Check | Size | After |
|---|---|---|---|---|---|---|---|
| P1-1 | **The end-to-end kit opens the page at a door** in a real browser, paired by `devices.allow`; the specs that hold no Electron handle (about 26 files first) run both ways | `client/desktop/e2e/window.ts`, `playwright.config.ts` | no test with a second client | no | a CI part, "the page at a door" | M | P0-1 |
| P1-2 | **A door's address is one rule, from the engine**: written in Rust, generated; main's `DOOR` and the page's `connect-src` take the doors this device joined, not `*.ts.net` | `client/desktop/src/hosts.ts:146`, `os-window/page.ts:83`, `engine/src/page.rs:72-79` | B2 | no (ADR 0124, decision 4, names `direct`) | a generated type; a test with a door under another name | S | – |
| P1-3 | **A file's address comes from the device's port**: the desktop answers `app://files/…`, a browser `<door>/b/<token>` and `/p/<token>`; the engine serves a Visual whole, and `apps/agents/desktop` goes | `client/ui/src/hooks/use-file-url.ts`, `apps/agents/pane/src/visual/visual-frame.ts`, `client/core/src/device.ts` | C1 | no | P1-1 shows a picture and a Visual in a browser | M | P1-1 |
| P1-4 | **Settings have one road**: the page writes by `keys.settings_set`, `_reset`, `_rename` and lists themes by the look's method; the bridge loses 4 channels and main its CLI child. In the same step a settings write becomes a command with a fact | `client/desktop/src/settings.ts`, `client/web/src/boot/desktop.ts:40,290-311`, `platform/keys/engine/src/lib.rs:526-672` | C2, part of A7 | no | the bridge ratchet falls by 4 | M | P0-6 |
| P1-5 | **The window reads the network; a machine's operations are the engine's** (ADR 0164, slices 3 and 4, plan #2313, on #2424): `hosts.toml` keeps ssh settings alone; probe, install, start and stop are engine methods over one Rust "run `banda` there"; `hosts.ts` keeps the route, about 1,150 lines and a service of 6 or 7 members | `client/desktop/src/hosts.ts`, `engine/src/there.rs`, `platform/devices/engine`, `client/web/src/settings/MachinesSettings.tsx`, `client/web/src/devices/asking.ts` | C9, part of B12 | no | the bridge ratchet falls by about 15; a file-size ceiling on `hosts.ts` | L, several | – (track 1 owns it) |
| P1-6 | **The engine says who is told.** `notifications` gains an engine part: what calls, the news, Quiet as the Person's setting; `engine/src/tell.rs` and `teller.ts` become one rule; the page says only where the Person looks. Push goes through the outbox behind a transport: Web Push now, a gateway later | `platform/notifications/`, `engine/src/tell.rs`, `platform/devices/engine/src/push.rs`, `client/web/src/calls/` | C3, C11 | no (ADR 0056, decision 1, says it moves) | a page test: a second client decides nothing (`RANKING`, `AGENT_READERS` fall to 0) | L, 3 PRs | P1-1 |
| P1-7 | **The device road.** What the engine asks goes to one device, or to where the Person is, by a capability; many devices hold it at once; `keys.act` reaches a browser and the phone; main keeps its tabs | `kernel/src/window.rs`, `platform/keys/engine`, `client/desktop/src/road.ts`, `acts.ts`, `client/core/src/device.ts` | C4 | **yes**: amends ADR 0029, decision 2; carries out ADR 0082's device request | a kernel test with two holders | M-L | Roma, P1-1 |
| P1-8 | **The engine lets go of a Pane's work**: workspaces says a Pane left every arrangement; the terminal hears it and stops its program; `let-go.ts` goes | `platform/workspaces/engine`, `apps/terminal/engine`, `apps/terminal/app.toml` (a listen), `client/web/src/window/let-go.ts` | C8 | no | an engine test with no window | S-M | – |
| P1-9 | **The engine says where a Task stands, whole** (ADR 0169, steps 5 and 6, plan #2399): the look, what the Agent does, stuck, the Later clock; `marks.ts` and `status.ts:106-190` go | `apps/agents/engine/src/standing.rs`, `client/ui/src/status.ts`, `apps/agents/pane/src/list/marks.ts`, `client/web/src/calls/stores.ts:234-262` | C5 | no | the fold ratchet; `counted.json` cases | M | – (in play) |
| P1-10 | **A sequence a Pane runs becomes one command of the engine**: the git button's whole run; rewind with files; Files' bulk rename and its undo | `apps/git/engine`, `apps/git/pane/src/chain.ts`, `apps/agents/pane/src/thread/session.ts:805-828`, `apps/files/pane/src/acts.tsx`, `undo.ts` | C7 | **for git**: it asks an Agent for words, so one App would call another; it needs an intent (ADR 0157) or Roma's other road | each has an engine test that ends with no client | M each, 3 PRs | Roma, for git |
| P1-11 | **The engine says what may be done to an Item** (`can`), as it does for a turn; the fallback account of a new Task is the engine's rule | `apps/agents/engine`, `apps/agents/pane/src/list/items.ts`, `client/ui/src/hooks/use-starts-on.ts:69-92`, `platform/harnesses/engine` | C12 (part) | no | checkpoints for Items | M | – |
| P1-12 | **The page never gets the owner's secret**: main waits for the pairing or says why not; `EngineAt` loses its `secret` arm | `client/desktop/src/engine.ts:182-206`, `client/core/src/device.ts:27-29` | A13 | no | a type: the arm is gone | S-M | every engine a window may start has a door |

### Phase 2. The engine runs on a server

First the Person's own server reached from anywhere, then a company's
computer with a machine for each Person (2b), then a machine in Banda
Cloud. Almost none of it is in the kernel.

| ID | What changes | Files | It removes | New ADR | Check | Size | After |
|---|---|---|---|---|---|---|---|
| P2-1 | **A server test first**: a CI part starts `banda serve` in a plain container, with no D-Bus, display, keyring or user manager, and runs a smoke by the protocol: add a Project, send to the fake agent, follow, stop | `ci/`, `.github/workflows/ci.yml`, `engine/tests/` | B14 becomes known; every later step has a place to prove itself | no | itself | M | P0-1 |
| P2-2 | **A profile of modules**: `app.toml` says where a part runs (`runs-on = ["desktop"]`), and `banda serve --profile server` builds none of `screen`, keep-awake, the updater's self-move, the tailnet door or the desktop probes | `engine/build.rs:236-243`, `engine/src/serve.rs:303`, each `app.toml` | B8 | **short**: a field of the manifest (amends ADR 0022) | P2-1 lists the modules a server has | M | P2-1 |
| P2-3 | **The listener is a setting**: the door's bind address and its public address; a list of proxies whose headers it trusts; `/healthz`; TLS by the proxy first | `engine/src/places.rs:32`, `engine/src/serve.rs`, `platform/devices/engine/src/served.rs`, `kernel/src/api.rs:468-477` | B1, B13 | **short**: the `direct` route (amends ADR 0124, decision 4). The API's port stays on loopback | P2-1 reaches the door from outside the container | S-M | P1-2 |
| P2-4 | **Bounds and liveness**: the engine pings and ends a silent session; a largest frame; a cap on calls in flight and on subscriptions in a session; a bounded queue that refuses `busy` | `kernel/src/api.rs:655-664,722,816` | B4 | no | the unbounded-channel ratchet falls by 2; a test floods one session | S-M | P0-5 |
| P2-5 | **The request record**: one span and one line for each call at `Kernel::answer_in`, the one door for the API, the door and callers inside: method, scope, kind of caller, device, command, wait in the queue, time, outcome. `BANDA_LOG_FORMAT=json`. Counts as text in `banda status`: the writer's queue, the outbox, sessions, open stores, programs started | `kernel/src/router.rs:300`, `kernel/src/store.rs:648-710`, `kernel/src/outbox.rs:475-537`, `engine/src/main.rs:934-959`, `engine/src/status.rs` | B5 | no | a test reads the record of a call | M, 2 PRs | – |
| P2-6 | **`projects.backup`**: one artefact for a backup and for a move: SQLite's online backup, the blobs, the manifest, at one moment | `kernel/src/export.rs`, `kernel/src/project.rs`, `engine/src/export.rs` | B6 | no (ADR 0085, decision 11, stands unbuilt) | a test restores it on a second engine | M-L | – |
| P2-7 | **A Project opens when asked and closes when idle**, with a cap on open stores; what must wake a closed one (a Later, a watch, an effect that waits) is an index in the machine's store | `kernel/src/scopes.rs:220-285`, `kernel/src/project.rs`, the modules with timers | B3 | no | a test with more Projects than the cap | L | P2-5 (to see it) |
| P2-8 | **A restart that cuts no turn.** First a drain: the engine waits for turns to end, within a time, before a deploy moves it, and a turn that had not begun starts again by itself. Later a holder that keeps a Harness's process across the engine's restart | `apps/agents/engine/src/lib.rs:2594-2604`, `rules/moves.rs:277-283`, `platform/updates/engine/src/restart.rs` | B7 | **yes**: what a restart does to a turn and a queue (it changes the `cut short` rule ADR 0018 records, and adds to ADR 0086) | an engine test restarts under a running turn | M, then L | Roma |
| P2-9 | **An update that cannot strand a store**: a test first that moves onto a copy with a new migration and falls back; then the fix it shows (no fall back once a store migrated, or a snapshot before) | `platform/updates/engine/src/guard.rs`, `kernel/src/store.rs:1087-1099` | B9 | no | that test | S, then M | – |
| P2-10 | **An Environment for a server**: a Harness in a box or under an OS user of its own, behind the port there is; or the fence turned on in a container that allows user namespaces | `platform/environments/`, `kernel/src/environment.rs`, `engine/src/fence.rs` | A14, B10 | **yes**: ADR 0084's later steps and the fence designed whole (ADR 0115 waits for exactly this) | the fence's tests in the server container | L | Roma |
| P2-11 | Chromium in a container: how the sandbox is found, and what is said where it cannot hold | `apps/browser/engine/src/chromium.rs:432-436` | B11 | Roma's word on the sandbox | P2-1 opens a tab | S-M | P2-1 |
| P2-12 | A port of a machine opens with no ssh: a forward through the door, by a token for one port and the Person's gesture | the door, `client/desktop/src/forward.ts` | B12 | **yes**: it reaches a machine's loopback | a door test | L | P2-3 |
| P2-13 | A device says its own facts by a call, and the look is served for that device | `platform/look/engine/src/module.rs:343`, `engine/src/apps.rs:156-161`, `client/desktop/src/os-window/system.ts` | one look for a whole machine | no | a test with two devices | S-M | – |

**2b. Many machines on one computer** (§5.5): a machine for each Person
and one for a team, on a company's computer. It is also what a host of
Banda Cloud does, so it is built once. One ADR, "A computer of many
machines", with P2-3's.

| ID | What changes | Files | It removes | New ADR | Check | Size | After |
|---|---|---|---|---|---|---|---|
| P2-14 | **Several machines on one computer, tried first**: two OS users, each with `banda serve` as its own service, from boot, for a user who never logs in. What collides is listed and fixed: the door's port, the address it is served on, anything kept in a folder both reach. An engine's memory and start are measured here | `engine/src/places.rs:115-138`, `engine/src/service.rs` | – | no | check 23 | S-M | P2-1 |
| P2-15 | **One address for many doors**: a machine's door has a name behind a front; first a proxy's configuration that Banda writes, which routes by that name; the door trusts that proxy's headers and no other's | `engine/src/places.rs`, `platform/devices/engine/src/served.rs` | B1, for many | **yes** | door tests behind a proxy | M | P2-3, P2-14 |
| P2-16 | **Adding a Person or a team to a computer is one command of its admin**: the OS user, the unit, the door's name, the limits the operating system holds (a systemd slice: memory, CPU, tasks) and the first invitation. Removing one stops its engine and keeps its data until told | a new part of the CLI, beside `engine/src/service.rs` | – | the same | a test in the server container | M | P2-14, P2-15 |
| P2-17 | **One program, many engines**: one install every engine there runs; an update restarts each by its drain; the admin's list says each machine's version, health and size | `platform/updates/engine`, `engine/src/service.rs` | B8, for many | no | the container test updates two | M | P2-2, P2-8, P2-16 |
| P2-18 | **What an admin sets once for every machine there**: Harness entries and the models' address, under each machine's own settings | `platform/harnesses/engine`, the settings' one writer | – | the same | a settings test with two layers | S-M | P2-16; when a company asks |

### Phase 3. Who acts

**3a. The base, which nobody sees.** It changes no behaviour, so it can
land before any decision about teams, and it should: P3-3 is dearer each
week.

| ID | What changes | Files | It removes | New ADR | Check | Size | After |
|---|---|---|---|---|---|---|---|
| P3-1 | **One caller of `decide`**: `Kernel::allowed(caller, right, scope)` with `Standing`; 13 sites become one. A module's rule that asks what kind the caller is asks a right or the wall instead | `kernel/src/access.rs`, `router.rs:102-143,378`, `scopes.rs:340-385`, `module.rs:459-484`, `project.rs:1171-1226`; about 40 sites in modules | A2 | no | a scan: `access::decide` has one caller; `Participant::Person` in a module's rules is a list that falls from 40 | M | P0-7 |
| P3-2 | **`Caller` regrouped into who, via and within; Identity answers a `Caller` with when it ends**, and an API session ends when its identity does | `kernel/src/access.rs:72-101`, `kernel/src/api.rs:334-349,603-604`, `kernel/src/module.rs:277-298` | A8; `Call`'s 8 `Option`s | no | the width ratchet falls | M | P3-1 |
| P3-3 | **Every record says where it came from**: events and receipts gain the device, the pass or Task it came through, and the command; the kernel fills them, never a module. A kind of author a build does not know reads as unknown and fails no log. Banda's own writes get a kind of their own | `kernel/src/store.rs:60-87`, `kernel/src/events.rs:13-30,112-121`, `kernel/src/outbox.rs:54-61` | A6 | **short**: a format kept on disk (amends ADR 0002) | the checkpoints; a test reads an old log | M | – |
| P3-4 | **An act leaves a record.** A method that acts is a command; the list of acting `call`s falls from 48. A stream of input, as a terminal's keys, is recorded once for its session, not for each key | `apps/git/engine/src/lib.rs:178-211`, `apps/pulls/engine/src/lib.rs:110`, `apps/files/engine`, `apps/terminal/engine`, `engine/src/apps.rs:952` | A7 | no (ADR 0082, decision 4) | that list | M-L, one PR an App | P0-7 |
| P3-5 | **`projects.*` go by the write path**: receipts, facts by `Tx`, in the machine's store (the vision's A1) | `kernel/src/projects.rs`, `kernel/src/project.rs:575-608` | A12 | no | the kernel's tests of a resend | M-L | – |
| P3-6 | **Reaching a path is a rule the kernel is asked**: the owner any path; anyone else inside the Projects they stand in. A byte token is bound to the session that asked | `kernel/src/reach.rs:27-51`, `apps/files/engine/src/lib.rs:457-512`, `platform/bytes/engine/src/lib.rs:25-27,170-178` | A4 | no | a matrix test with a caller who is not the owner | M | P3-1 |
| P3-7 | **A sign-in is asked for someone**: the GitHub token, the ssh agent and a Harness Account come from a port that is told for whom and for which Project; today it answers the owner's. `gh.rs` leaves the kernel with it | `kernel/src/gh.rs`, `platform/harnesses/engine/src/github.rs:28-41`, `apps/agents/engine/src/live.rs:348-419`, `platform/git-cli/src/lib.rs:286-306` | A5, A11 (the seam), E4 (part) | no | the kernel names no `gh` | M | – |

**3b. Members and roles.** On the main line since 2026-12-07: people
work together in the team's machine from the first day (§5.5). One ADR
first, "A Project has members, and a role says what each may do", with
Roma's answers to §9.2's questions 3 to 6 and 19 to 21 in it. It is
written while 3a lands.

| ID | What changes | Files | It removes | Check | Size | After |
|---|---|---|---|---|---|---|
| P3-8 | A Person's marks on a Task are that Person's: seen, archived, Later and cleared by (Task, Person); today's columns become the owner's | `apps/agents/engine/src/store.rs:157-212`, `standing.rs`, `marks.rs`, `laters.rs` | A10 | a test with two Persons | M | the ADR, P5-2 |
| P3-9 | One PersonId on every machine of the Person's network; what a machine recorded under the owner it minted is read through a table of names it had, and no log is rewritten | `engine/src/places.rs:411-423`, `platform/devices/engine` (the network), `kernel/src/scopes.rs` | A1 (half) | a test joins two machines | M | the ADR |
| P3-10 | Members: a kernel table in the Project's store, `projects.invite`, `members`, `role`, `remove`, each with a fact; the roles' table in `access.rs`; `welcome` says who the session is and what it may do; a pass names the Person its Task works for | `kernel/src/projects.rs`, `access.rs`, `api.rs`, `passes.rs` | A1, A2 | the matrix test, grown by roles | M-L | P3-1 to P3-6, P3-9 |
| P3-11 | **A Person comes in by an invitation**, with no service of ours: an invitation names a Person and a role; the device it pairs acts as that Person and never as the owner; a session ends when its member is removed. The first adapter of the Identity port beside the owner's | `platform/devices/engine/src/lib.rs:1246,1506`, `kernel/src/api.rs`, `kernel/src/devices.rs` | A3, A8 | check 25; door tests | M-L | P3-2, P3-10 |
| P3-12 | Taking a right away ends what runs under it: subscriptions and streams of a session ask again | `kernel/src/router.rs:572-600`, `kernel/src/api.rs` | A9 | a test removes a member mid-follow | S-M | P3-10 |
| P3-13 | `banda audit`: who did what, read from receipts and facts; how long receipts are kept for it | `engine/src/`, `kernel/src/store.rs:541-564` | – | a CLI test | M | P3-3, P3-4 |
| P3-14 | **A shared Task says who**: each message carries the Person who wrote it, and the window shows it where a Project has more than one member; a Question is asked of the Person the turn works for; who is told is decided for each Person. A mock first | `apps/agents/engine/src/` (a message's writer), `platform/notifications` (P1-6), the agents Pane | A6, as shown | a test with two Persons in one Task | M | P3-3, P3-10, P1-6; Roma, for the mock |
| P3-15 | **An identity from outside, later**: OIDC, Banda Cloud's at `auth.banda.so` (ADR 0081, decision 7) or a company's own, is one more adapter of the Identity port and maps a subject to a PersonId the machine keeps; a pairing Banda Cloud brokers and a device approves | `kernel/src/api.rs`, `platform/devices/engine`, a new adapter | – | door tests | L | P3-11; with Banda Cloud's auth |

### Phase 4. A thin client on a weak link

| ID | What changes | Files | It removes | New ADR | Check | Size | After |
|---|---|---|---|---|---|---|---|
| P4-1 | **A Task is read in pages**: the latest N entries with `at`, `earlier` by a cursor, a tool's output by reference. The Task list in pages, and a read of one row | `apps/agents/engine/src/store.rs:2223-2229`, `lib.rs:1509-1548`, `apps/agents/pane/src/thread/state.ts`, `list/list.ts:108-127` | D1 | no | a test with a Task of 10,000 entries; a largest frame in P2-4 | M-L | – |
| P4-2 | **Bytes over HTTP both ways**: an upload route that answers a token; a picture in a message is a token | `kernel/src/api.rs:370-374`, `platform/bytes/engine`, `apps/agents/engine/src/lib.rs:690-695`, `images.rs` | D5 | no | a door test uploads | M | P1-3 |
| P4-3 | **Versions that mean something**: a range at the API; the contract check against the oldest client still supported, facts too; the rule for raising `PROTOCOL` written down | `kernel/src/api.rs:584`, `kernel/src/devices.rs:89-92`, `scripts/contract.mjs` | D3 | **short**: how long an old client is carried (amends ADR 0014) | `contract.mjs` | S-M | P4-4 for facts |
| P4-4 | **`facts!`**: each module declares its facts once: kind, version, typed payload, published or its own; the TypeScript type is generated; `emit` takes only one of them; a hearer decodes a type, not a `Value` (the vision's B7) | `kernel/src/methods.rs` (beside `methods!`), `kernel/src/store.rs:280`, the 38 emit sites, `apps/pulls/engine/src/heard.rs:148-196`, `sdk/contract/src/agents.ts:205-213` | D2 | no (ADR 0082, decisions 2 and 5) | no emit past the table; `contract.mjs` covers facts | L, one PR a module | – |
| P4-5 | **Views from the engine**: a fact of the Task list carries the row whole, so the list folds nothing; one read of a machine's inbox in place of a `Watch` for each module and Project | `apps/agents/engine`, `apps/agents/pane/src/list/list.ts`, `client/web/src/calls/Watches.tsx`, `stores.ts` | C6 (the list and the inbox) | no (the vision's `item@1`) | the fold ratchet falls from 6 files | M-L, 2 PRs | P4-4, P1-9 |
| P4-6 | **Pieces of a reply leave the durable log**: a stream while an item is written, one fact when it is whole (the vision's B12). Measure first, with real recordings | `apps/agents/engine/src/transcript.rs`, `transcript/output.rs`, `store.rs:2195-2218`, the Pane's `live-*.ts` | D4 | **yes**: amends ADR 0002, decision 6 | a recording's facts counted before and after | M-L | Roma, P4-4 |
| P4-7 | `resync`: a subscription too far behind is told to read its view again | `kernel/src/api.rs`, `sdk/contract/src/engine.ts`, `client/ui/src/hooks/use-live.ts` | part of D4 | no | a contract test | S | – |
| P4-8 | Only if a measurement asks: many events in one frame, and compression, as the first protocol 2 | `kernel/src/api.rs`, `sdk/contract/src/engine.ts` | – | no | P4-3 | M | P4-3 |
| P4-9 | **One test kit, two makers**: in process, or at a door of an engine anywhere; the checkpoints and the cases become material a client in any language can run | the nine `World` kits, `apps/agents/pane/src/thread/checkpoints.test.ts` | D8 | no | the kit runs against P2-1's container | M-L | P2-1 |

**4b. What a native shell needs of the page** (§5.6). One ADR, "The phone
is a native shell, and a Pane is a page in it". The app itself is a new
part and no refactoring.

| ID | What changes | Files | It removes | New ADR | Check | Size | After |
|---|---|---|---|---|---|---|---|
| P4-10 | **The device's port has a third adapter, a shell's**: the key (the page asks the shell to sign, by a key in the phone's keystore), storage, a file's address, push and what is a device's by nature come over one typed bridge. Its table is one list with Electron's and carries no rule | `client/web/src/boot/` (beside `desktop.ts` and `browser.ts`) | – | **yes** | check 24 | M | P1-3, P1-4, P1-7 |
| P4-11 | **A push any device can take**: a device says how it is reached (Web Push, APNs, FCM); the engine seals what it sends and a gateway carries it; only the devices of the Person who is told hear it | `platform/devices/engine/src/push.rs:47-60` | C11 | the same; the gateway is Banda Cloud's or a company's own | push tests with a gateway of the test's | M | P1-6 |
| P4-12 | **A Pane alone, and the composer behind one door** (stage 2): the page draws one Pane with no Bar, list or input when the shell says which; the composer's model (what Send does, steer or queue, slash, an attachment by its token, who and how as data) is apart from its drawing, so a native input drives it over the bridge | `client/web/src/phone/`, `apps/agents/pane/src/composer/` | C12, in part | the same | a page test drives the composer with no input of the DOM | M-L | P4-10, P4-2 |
| P4-13 | **The contract's client runs where there is no browser** (stage 3): its crypto (Ed25519, HMAC) and its storage come from a port | `sdk/contract/src/door.ts:166-174,352-374`, `client/core/src/queue.ts:196-202` | D7 | no | check 11; the core's tests run with no WebCrypto | M | – |
| P4-14 | **The list's rows and the calls live in the core** (stage 3), as ADR 0089, decision 1, planned: the items and calls stores and read-then-follow, with no React. With a row sent whole (P4-5), a native list needs no more: the sidebar's model stays where it is | `client/web/src/calls/stores.ts`, `fold.ts`, `client/ui/src/hooks/use-live.ts` | C6, C10 | no | the no-DOM lint | M | P4-5, P1-9 |

### Phase 5. Structure that serves the steps above

Behaviour unchanged. A step is taken when a phase touches its files, not
before. One exception since 2026-12-08: P5-1 to P5-5, in `apps/agents`,
are the `agents` track and run now (§1.4).

| ID | What changes | Files | It serves | Check | Size |
|---|---|---|---|---|---|
| P5-1 | agents: the store calls no rule (5 sites); `model` imports no rule; the edges between the nine contexts are a list that falls | `apps/agents/engine/src/store.rs:1111,2346,2412,3129,3288`, `model.rs` | every step in agents | `apps/agents/engine/tests/architecture.rs` | S |
| P5-2 | agents: `store.rs` splits by its tables' owners (#1860); marks, the Plan, where a Task stands and Later leave the shared row's 29 columns behind their own doors | `apps/agents/engine/src/store.rs` | P3-8, P4-1 | one writer for a table, by file | M-L, several |
| P5-3 | agents: the core commands (`send`, `fork`, `rewind`, `edit`, `retry`) leave `lib.rs`, which keeps the table and the dispatch | `apps/agents/engine/src/lib.rs:1438-2822` | P1-10, P2-8 | a ceiling on `lib.rs` | M |
| P5-4 | agents: the Harnesses' account settings leave the agents Pane for the harnesses' | `apps/agents/pane/src/settings/`, `platform/harnesses/pane` | the Harness-name ratchet falls by 28 | that ratchet | S-M |
| P5-5 | agents: the 11 step methods of a move, public for a window from before ADR 0125, stop being methods | `apps/agents/engine/src/to_project.rs`, `to_machine.rs` | 70 methods become 59 | `Contract-Break:` | S |
| P5-6 | The module interface: delete what has no caller (8 methods, the worker lease, §9.2 question 11); the widths are held by P0-5 and fall with P3-2. No redesign of `ModuleProject` now | `kernel/src/project.rs`, `kernel/src/store.rs`, `kernel/src/outbox.rs` | E1 | the width ratchet | S |
| P5-7 | The engine crate: the fence's policy moves beside the Environment; the Task move's saga moves to agents, with typed calls for its 16 names | `engine/src/fence.rs:191-891`, `engine/src/reach.rs:317-474` | P2-2, P2-10 | a ceiling on `engine/src` features | M, 2 PRs |
| P5-8 | harnesses: one place for what a Harness kind is; the home is read through the places port | `platform/harnesses/engine/src/` (about 12 files) | P3-7, P2-1 | the `$HOME` ratchet falls | M |
| P5-9 | The Tiling's last 20 moves by key go to the Rust model (#1799) | `client/web/src/tiling/model.ts:562-1109` | one model | the parity traces | M |
| P5-10 | The browser's Pane is cut where it already divides: the Person's pages, Electron's; a machine's tab, any client's. One owner, with shared cases, for the rules of an Agent on a tab | `apps/browser/pane/src/BrowserPane.tsx`, `apps/browser/engine/src/site.rs`, `apps/browser/desktop/src/drive.ts` | the phone shows a machine's tab; E10 | shared cases | M |
| P5-11 | When touched, not before: `https`, `watching` and `host/` leave the kernel crate; the settings-file framework leaves `banda-look` | `kernel/src/`, `platform/look/engine` | build times, E4, E9 | the kernel's dependencies | S each |

### Phase 6. The App API, before a stranger depends on it

| ID | What changes | Files | Check | Size |
|---|---|---|---|---|
| P6-1 | Say what is frozen: accept ADRs 0126, 0147 and 0148, or mark App API 1 unstable until P6-2 to P6-7 (§9.2, question 10) | `docs/adr/README.md`, `apps/README.md` | – | S |
| P6-2 | The worker's call names no host path: `project.folder` leaves it, or becomes a handle | `platform/apps/engine/src/` (the worker's lines) | the goldens, with a `Contract-Break:` | S |
| P6-3 | SQL as the data interface is a decision, with a stated subset that a check holds: no `ATTACH`, no `PRAGMA`, no other App's tables | `platform/apps/engine/src/`, `kernel/src/tables.rs` | a test of each refusal | S-M |
| P6-4 | `[mcp] command` is refused for an App not from Banda until the fence holds by default | `platform/apps/engine/src/folder.rs` | a test | S |
| P6-5 | `needs` can say what an App uses (the network: these hosts), even where only a later fence holds it | `platform/apps/engine/src/folder.rs:45-76` | a golden | S-M |
| P6-6 | `by` keeps room for what the caller may do in the Project | the worker's lines | a golden | S |
| P6-7 | The contract says a worker holds nothing between calls, so the engine may run one for each Project | `platform/apps/README.md`, `worker.rs` | a test restarts the worker between two calls | S |
| P6-8 | A golden for each version of the App API | `platform/apps/engine/tests/goldens.rs` | itself | S |

### 6.1 What depends on what, and what runs side by side

```mermaid
flowchart LR
  P0["Phase 0: ground"] --> P1["Phase 1: the engine works alone"]
  P0 --> P2["Phase 2: the engine runs on a server"]
  P0 --> P3a["Phase 3a: the base of access"]
  P2 --> C1["The Person's own server, from anywhere"]
  P1 --> C1
  P2 --> P2b["Phase 2b: many machines on one computer"]
  P2b --> CO1["A company's computer: a machine for each Person"]
  P3a --> P3b["Phase 3b: members, roles, an invitation for a Person"]
  ADR["The members ADR"] --> P3b
  P3b --> CO2["The team's machine: people work together"]
  CO1 --> CO2
  C1 --> C2["A machine in Banda Cloud"]
  P2b --> C2
  P315["P3-15: an identity from outside"] --> C2
  P1 --> S1["The phone 1: the shell"]
  P4a["P4-1, P4-2: pages, bytes"] --> S1
  P410["P4-10, P4-11: the shell's adapter, push"] --> S1
  S1 --> S2["The phone 2: a native input (P4-12)"]
  S2 --> S3["The phone 3: a native list (P4-5, P4-13, P4-14)"]
  P5["Phase 5: structure"] -.-> P1 & P3b & P4a
```

- **Four lanes at once after phase 0**, as they meet in few files: the
  window and the platform (phase 1; tracks 1 and 3 hold most of it
  already); the engine crate (phase 2 and 2b); the kernel (phase 3, one
  session at a time: `api.rs`, `router.rs` and `module.rs` are files many
  touch); the agents module (P4-1, P5-1 to P5-3).
- **Phase 3 is no longer behind the others.** 3a starts as phase 0 ends,
  and the members ADR is written while it lands, so that 3b starts the
  day 3a is done.
- **The shortest way to the Person's own server from anywhere**: P0-1,
  P1-2, P1-3, P1-4, P2-1, P2-2, P2-3, P2-4, P2-5, P2-6. Ten steps; none
  waits for Roma but the two short ADRs of P2-2 and P2-3.
- **The shortest way to a company's computer where each Person has a
  machine**: those ten, then P2-14, P2-15 and P2-16. P2-8 (the drain) and
  P2-17 come before the first update there. Nothing of it is in the
  kernel.
- **The shortest way to people working together in the team's machine**:
  P0-7, P3-1 to P3-6, the ADR, P5-2, P3-8, P3-10, P3-11, P3-12 and P3-14.
  One PersonId (P3-9), a sign-in asked for someone (P3-7) and the audit's
  command (P3-13) can follow. P2-10 is not on it.
- **The shortest way to the phone's first stage**: P1-1, P1-3, P1-4,
  P1-6, P1-7, P1-9, P4-1, P4-2, P2-4, then P4-10 and P4-11, with P1-2 and
  P2-3 for a door it can reach. Stage 2 adds P4-12; stage 3 adds P4-5,
  P4-13 and P4-14.
- **About 115 PRs in 87 steps**: some 12 in phase 0, 20 in phase 1, 22 in
  phase 2, 20 in phase 3, 19 in phase 4, 15 in phase 5 and 8 in phase 6.
  Eight steps are L. Three steps are in plans that run already: P1-5
  (#2313), P1-9 (#2399) and P5-9 (#1799).

## 7. New checks

Each follows the pattern of `kernel/tests/architecture.rs` and the
environments' check: a scan of the source with test code cut out, a list
with a reason for each entry, an inverse test that fails on a stale entry,
and a test of the check itself. The first lists are measured on
`f242686eb` by regular expressions, so read them as ±10%.

| # | The rule | How | First list | Where | Step |
|---|---|---|---|---|---|
| 1 | A module writes files only under the folder the kernel gave it | scan for `fs::write`, `create_dir`, `remove_*`, `rename`, `copy`, `File::create`, `OpenOptions`, tokio's, `symlink`; listed by file | 50 files, about 240 places | `kernel/tests/architecture.rs` | P0-5 |
| 2 | No channel is unbounded | scan for `unbounded_channel(` and std's `mpsc::channel()` | 12 files, 17 | `kernel/tests/architecture.rs` | P0-5 |
| 3 | Only the places port reads the home and the user's folders | scan for `dirs::`, `home_dir`, `env::var("HOME")` | 24 files, 53 places | `platform/environments/tests/architecture.rs` | P0-5 |
| 4 | Only listed parts open a connection out | scan for the kernel's `https` client and raw sockets | 9 files, 21 | `kernel/tests/architecture.rs` | P0-5 |
| 5 | A Harness is named only in the adapters and the Harnesses' registry | scan for the Harness IDs as string literals | Rust 2 files, 5; TypeScript 8 files, about 18 | `apps/agents/engine/tests/architecture.rs`, `client/web/src/architecture.test.ts` | P0-5 |
| 6 | What a module's author faces does not widen | count the methods of `Module` and `ModuleProject` and the fields of `Call` and `Caller` | 25, 46, 12, 8 | `kernel/tests/architecture.rs` | P0-5 |
| 7 | The bridge does not grow, and what in it is a function with knowledge falls to none | count the leaves of the bridge's tables by the AST; a second list names the leaves that are no window's nature | 80; about 26 | `client/desktop/src/architecture.test.ts` | P0-6 |
| 8 | The page folds a fact only in listed files, each with a parity test | AST: a `Source.apply` that answers anything but "read again" | 6 files, 4 with no parity yet | `client/web/src/architecture.test.ts` | P0-6 |
| 9 | No file grows past its size | lines of each non-test file against a ceiling; a listed file's number only falls | Rust over 1,000: 20; TypeScript: 12 | `engine/src/apps.rs` tests; beside `WINDOW_LINES` | P0-6 |
| 10 | Every Pane, an App's or the platform's, imports only the API | one walk over every `*/pane/src` in place of seven copies | 3 platform Panes to bring under it | `client/ui/src/testing/architecture.ts` | P0-6 |
| 11 | The contract's client needs no DOM | the core's lint widened to `sdk/contract/src/**` | about 14 places | `eslint.config.js` | P0-6 |
| 12 | The lists only fall | compare every named list with the merge base; a rise needs a `List-Raise:` trailer | none | `scripts/`, `scripts/check.sh` | P0-4 |
| 13 | Every method's right is in one table a reviewer reads | generate `method → right, does, kind, tool, pass, guest`; a test rewrites it and fails once | 300 rows, no list | `engine/src/apps.rs` tests | P0-7 |
| 14 | Each kind of caller may do exactly what its rights say | a matrix: owner, another Person, an Agent in a trusted and an untrusted Project, a guest, a device, later each role, against the six rights | none | `kernel/tests/` | P0-7, grown by P3-10 |
| 15 | `decide` has one caller; a module's rule asks a right, never the caller's kind | scan for `access::decide(` and for `Participant::Person` in modules | 13 → 1; 40, falling | `kernel/tests/architecture.rs` | P3-1 |
| 16 | A method that acts is a command | from the generated table: `does = act` and `kind = call` | 48, each with its reason | `engine/src/apps.rs:952` (the list there has 15) | P3-4 |
| 17 | The engine runs with no desktop | start it in a plain container and run a smoke by the protocol | none | CI | P2-1 |
| 18 | A second client shows the same and carries no rule | the specs with no Electron handle run in a browser at a door | the specs not yet ported | `client/desktop/e2e` | P1-1 |
| 19 | No fact is emitted past its module's table; a payload does not change under one version | `emit` takes a declared fact; `scripts/contract.mjs` compares each fact's type with the oldest supported client | 38 emit sites to bring under it | `kernel/src/store.rs`, `scripts/contract.mjs` | P4-4, P4-3 |
| 20 | A sequence of acts is the engine's | a Pane's function that awaits two acts in a row is listed | about 5 | `client/web/src/architecture.test.ts` | P1-10 |
| 21 | The engine crate holds no feature | lines of `engine/src` outside the composition, the CLI and `mcp`, as a ceiling | about 4,500 | `engine/src/apps.rs` tests | P5-7 |
| 22 | The store of `apps/agents` calls no rule, and its contexts' edges only fall | scan of `use crate::` between the listed context files | 5; the edges as counted | `apps/agents/engine/tests/architecture.rs` | P5-1 |
| 23 | Several machines run on one computer, and none reaches another | the server container starts two OS users' engines; a smoke at each door; one's pass and one's device are refused at the other | none | CI | P2-14 |
| 24 | A shell carries no rule | check 7's two lists cover every shell's bridge: Electron's and the phone's | the phone's starts empty | `client/desktop/src/architecture.test.ts`, and the phone's beside it | P4-10 |
| 25 | A device let in for a Person is never the owner | check 14's matrix gains an invited member's device, for each role, against the six rights | none | `kernel/tests/` | P3-11 |

Three checks asked for need no new test. "`client/core` imports no DOM"
exists (`client/web/src/architecture.test.ts:1819-1984`,
`eslint.config.js:66-134`). "Every method has a right" holds at compile
time (`kernel/src/methods.rs:348`); check 13 makes it readable. "Every
event has a version" holds at compile time; check 19 makes the version
mean something.

## 8. What is not touched, and why

Deep, working, and in the way of none of the three steps. A PR of this
plan that changes one of these is doing the wrong thing.

| What | Why it stays |
|---|---|
| The write path: `kernel/src/store.rs`, receipts, `Tx`, `outbox.rs` | Three calls hide a run-once command, its order and its effects. P3-3 adds columns; P3-5 brings one more caller. Nothing else |
| Durable listeners (`cursors.rs`), the tables authorizer (`tables.rs`) | Deep, and held at run time |
| `methods!` | One line a method gives the right, the dispatch, the type and the tool. `facts!` is built beside it, in its image |
| `access::decide` as one pure function, and the six rights | The seam authorization needs is already cut; P3-1 changes its arguments, not its place |
| The door's handshake, device and host keys, passes | Needs no change for a relay or a proxy; already refuses the owner's secret from a network |
| The Environment port and its list | The one place a Project's program starts: where a box or an OS user goes |
| `Places`, moved by five variables | A container needs nothing more |
| The Tiling's crate, its traces and parity; an arrangement for each device | One rule in two places, by the same code |
| The one writer of settings; the look served by the engine; `bytes`; `sharing`'s courier; the updater's guard and `restart.rs` | Each deep; the plan changes who calls them, not what they are |
| In agents: `rules/moves.rs` + `writer.rs`, `acp/` and its recordings, `questions.rs`, `standing.rs`, `waits.rs`, `elsewhere.rs`'s carries, the checkpoints | The turn's life is one function and one writer; the adapter's border is clean. The split of P5-1 to P5-3 goes around them |
| A Task's move between machines | Built and tried (ADR 0116, 0125, 0150) |
| The engines of git, files, terminal and pulls | Deep, and they run with no window today. They gain records (P3-4), not a new shape |
| `client/web/src/sidebar/` | 9,001 lines behind 17 exports and one door a test holds |
| `client/core`: the router of machines, the queue, the routes, the cache | The part every client shares, with no DOM |
| `sdk/contract/src/engine.ts`: read and act, resends | The strongest part of the protocol for a weak link |
| Electron main's `os-window/`, `program.ts`, `editors.ts`, `forward.ts`, the bridge's table and preload | Native by nature, small interfaces |
| `client/ghostty`, the shadcn kit, the look's check, App API 1's goldens, `scripts/check.sh` as the one list | Vendored, or checks that work |
| Data at rest: table prefixes, the kinds in old logs, SQLite | Never rewritten. Banda promises export, not another database |

And six things this plan chooses not to do:

- **Not a tenant in the kernel, and not one engine for a whole
  company.** One engine for many Persons would rewrite the machine's scope
  (11 modules, the settings, the Accounts, the network) and make the
  engine the wall between people. Roma chose the other way on 2026-12-07:
  an engine for each Person and one for the team (§5.5).
- **Not an Environment for each Person now.** With an OS user for each
  machine, the operating system is the wall. P2-10 stays in the plan for
  a role below "works as this machine's owner", and leaves its critical
  path.
- **Not a second drawing of a Pane.** On the phone a Pane is the page
  (§5.6); only the input and, later, the list are native.
- **Not a split of `client/desktop/src/hosts.ts` as it is.** P1-5 deletes
  two thirds of it; a move first would be a second version of code that is
  leaving.
- **Not a rewrite of the Task's fold in the Pane** before the engine sends
  views (P4-5). It is well made and held by checkpoints.
- **Not a split of `apps/agents` into several Apps.** ADR 0138 stands;
  table prefixes are data at rest. The split is inside it.
- **Not a new shape for `ModuleProject`** (facets, capabilities) now. Hold
  its width, delete what has no caller, and design it once the first App
  from elsewhere runs in process.
- **Not a second protocol**, a reactive query engine, or a pool of
  readers before a measurement shows contention.

## 9. Risks, what Roma decides, and what was not checked

### 9.1 Risks of this plan

| Risk | Why it may happen | What limits it |
|---|---|---|
| **The factory outruns the kernel steps** | 60 PRs a day; P3-1 to P3-3 change `api.rs`, `router.rs` and `module.rs`, files many touch | Small PRs that change signatures and nothing else; one session holds the kernel lane; phase 0's checks land first, so a new call site of `decide` is refused the day after |
| **A format that cannot be taken back** | P3-3 (where a record came from), P3-8 (marks by Person), P3-10 (members) and P4-6 (no pieces in the log) change what is kept on disk, and the log is never rewritten | An ADR before each; optional columns filled by the kernel; a test that reads a log from before |
| **A role that promises more than the machine holds** | A member's Agent runs as the machine's OS user | Shared Projects live in the team's machine, whose OS user holds nothing personal (§5.5); the ADR and the window say that a member works as that user. A Person's own machine offers no role but viewer until P2-10 |
| **The members' formats are decided in a hurry** | "Together from the first day" puts P3-8, P3-10 and P3-3 ahead of the plan's other formats, and a log is never rewritten | The ADR first; 3a lands before; the first team runs them in the team's machine alone, where a mistake costs one machine's migration |
| **Many engines cost more than one** | An engine's memory and start were never measured, and a company's computer runs one for each Person and one more | P2-14 measures before anything is built on it; P2-7 closes what is idle |
| **A Project that sleeps misses its hour** | P2-7 closes idle stores; a Later, a watch and a waiting effect each need to wake one | An index of what wakes, in the machine's store; P2-7 comes after P2-5, so it can be seen; it is last in phase 2 for the Person's own server |
| **Views from the engine swell the facts** | A fact that carries a whole row is larger than a delta | Measure with P4-9's recordings before P4-5; a row is small beside a reply's pieces, which P4-6 removes |
| **The numbers here are not measurements** | No store, frame or start was timed | P2-1 and P2-5 come first in phase 2 so that P2-7, P4-6 and P4-8 are decided on numbers |
| **Too much at once** | 87 steps, once the running lines are closed | Phase 0 and the two shortest ways (§6.1) first; phase 5 only when touched; phase 6 only before the first App from elsewhere |
| **Roma's decisions are the scarcest input** | Nine questions are still open below | The calls that shape the plan are made (questions 1, 2 and 15 to 18). Phase 0 needs none; phases 2 and 3a need only short ADRs; the members ADR needs questions 3 to 6 and 19 to 21 |

### 9.2 What Roma decides

Each with the recommendation, and the steps it holds.

| # | The question | Recommendation | Holds |
|---|---|---|---|
| 1 | **"Multi-tenant": one engine for many Persons, or one engine for each?** | **Answered, 2026-12-07: one engine for each.** Banda Cloud is many tenants in its control plane alone. The first case is a company's own computer, with a machine for each Person and one for the team (§5.5) | the whole plan's shape; phase 2b |
| 2 | **The phone: a native shell around the page, or a client with no DOM?** | **Answered, 2026-12-07: a React Native shell, and a Pane is a page in a WebView**; the input native, then the list (§5.6). It needs the ADR that amends ADR 0089 and the vision's decision 15 | phase 4b; C10, D7 |
| 3 | **What does a role below owner mean while Agents run as the machine's OS user?** | In the team's machine, offer **owner, admin, member, viewer**: a member works as the team's OS user, where nothing personal is, and the ADR and the window say so. In a Person's own machine, offer viewer alone until P2-10 | the members ADR |
| 4 | **Whose sign-ins does a member's Agent use**: the Harness Account, the GitHub token, the ssh agent? | By where the work is: in a Person's machine their own, in the team's machine the company's. A member's own token for a push from the team's machine comes later, through the port of P3-7 | P3-7, P3-10 |
| 5 | **One PersonId**: what becomes of what a machine recorded under the owner it minted (ADR 0164's open point)? | A table of the names a Person had on that machine, read where a record is shown and where access is decided. No log is rewritten | P3-9 |
| 6 | **The words**: a person's account against a Harness's Account; a member of a Project against a Member of the network; an owner | "Banda account", always two words, for what a Person signs in to Banda Cloud with; "member" for a Person in a Project, and the network's become "its machines and devices"; "owner" is a role's name | the members ADR, `GLOSSARY.md` |
| 7 | **Pieces of a reply out of the durable log** (amends ADR 0002, decision 6) | Yes, after a measurement. Old logs stay as they are | P4-6 |
| 8 | **A turn across a restart** | A drain now: the engine waits for turns before a deploy, and a turn that had not begun starts by itself. A holder for the Harness's process later, with the terminal's (#462) | P2-8 |
| 9 | **Agents on a server, while the fence is off until designed whole** (ADR 0115) | Between tenants, the container; between people on a company's computer, the OS user (§5.5). Inside a machine, a Harness under an OS user or in a box of its own through the Environment port, rather than waiting for the fence to hold everywhere | P2-10 |
| 10 | **The App API**: accept ADRs 0126, 0147, 0148, or call it unstable? | Mark App API 1 unstable until P6-2 to P6-7, then accept the three together | phase 6 |
| 11 | **The worker's lease**, built for ADR 0082's A6 and called by nobody | Remove it until a worker asks; git keeps it | P5-6 |
| 12 | **The git button**: git asks an Agent to write the message, so one App would call another | An intent (ADR 0157): git asks "write words for this", and agents answers it | P1-10 |
| 13 | **Who holds this plan, and when does it start?** | **Answered, 2026-12-07 and 2026-12-08: the running lines are closed first; then nine tracks hold it** (§1.4): `ground`, `agents`, `server`, `cloud`, `client` and `browser` now; `phone`, `ux` and `arc` after. The kernel lane (phase 3) takes one session at a time. A session keeps GitHub in order: it labels what comes in, and closes only what Roma has seen listed | `docs/now.md`, GitHub |
| 14 | **A merge queue?** | Not yet. Check every push to `main` (P0-1) and build once (P0-3); a queue when a run is under ten minutes | P0-1 |
| 15 | **How do many Persons live on a company's computer?** | **Answered, 2026-12-07: an engine for each Person under their own OS user, and one for the team** | phase 2b; P2-10 off the critical path |
| 16 | **Do people work in one Project together from the first day?** | **Answered, 2026-12-07: yes.** Phase 3b runs beside phase 2, and the members ADR is the first to write | phase 3b |
| 17 | **How do people come in before Banda Cloud's auth, and must it work with no service of ours?** | **Answered, 2026-12-07: an invitation at the door**, for a Person. OIDC, ours or a company's own, is a later adapter | P3-11, P3-15 |
| 18 | **The phone's order** | **Answered, 2026-12-07: the shell, then a native input, then a native list** | P4-10 to P4-14 |
| 19 | **Is a Person in the team's machine the same PersonId as in their own machine there and on their laptop?** | Yes, where they have one: the invitation carries the PersonId their own machine has. Where they have none, the team's machine mints one, and the table of names of P3-9 joins them later | P3-9, P3-10, P3-11 |
| 20 | **Who is the owner of the team's machine?** | Nobody's Person: whoever holds its OS account, the company's admin. The first admin's role is given from that machine's CLI, and "owner" there is a role | the members ADR; P2-16 |
| 21 | **In a shared Task, who answers a Question and who is told?** | The Person the turn works for is asked and told; every member who may read sees it; an admin may answer | P3-14, P1-6 |
| 22 | **What does a company's admin see?** | Who is in, each machine's health, version and size, and the team's machine by their role there. A Person's own machine is not the admin's to read through Banda; the page that adds a Person says that whoever holds root on the computer can read its disk | P2-16, P2-17 |
| 23 | **Push with no service of ours** | Sealed, through Banda's gateway by default: Apple and Google take a push only from the app's own sender. The gateway is open, for a company that builds the app as its own | P4-11 |
| 24 | **How many people, and when?** Is the phone needed there from the start? | Roma's to say. It sizes P2-7, the limits of P2-16, and whether phase 4b starts beside phases 2 and 3 or after | the order |
| 25 | **The words for §5.5** | "Computer" for the hardware; a host and a machine stay what they are, so a company's computer holds several machines. `GLOSSARY.md` says so in the ADR of phase 2b | `GLOSSARY.md` |
| 26 | **React Native by Expo or bare; iOS or Android first** | For the phone's ADR; this plan needs neither answer | the phone's ADR |
| 27 | **How does a client with no UDP reach a machine by iroh?** A browser and a WebView cannot dial it; the desktop's main and the phone's shell can | A spike, as ADR 0081 says: the shell and main dial and hand the page a socket, against a relay's edge that passes TLS unopened. It decides P2-15 | the `cloud` track's first step; P2-15, P4-10 |

### 9.3 What was not checked

- **Nothing was run.** No build, no test, no engine in a container, no
  fence in a container, no browser at a door. "A check holds" means the
  check exists and reads right.
- **No size was measured**: a real Project's store, a turn's facts, a
  frame, a start with many Projects, memory for an open store. The 403
  bytes for a piece of a reply's envelope is worked out from the struct.
- **Inferred, and to be tried before it is acted on**: B9 (the updater's
  fall back against a migrated store); B14 (each desktop probe failing
  quietly on a server); that a browser at a door shows no picture (C1);
  that a right taken away does not end a running subscription (A9); that
  an Agent reads `engine.json` with the fence off (A14). One auditor's
  claim that `BANDA_UPDATES=off` may not stop a move onto a copy in place
  is not carried here: `platform/updates/engine/src/restart.rs:89`
  answers `Nothing` when updates are off.
- **Not read whole**: `client/web/src/settings/MachinesSettings.tsx` and
  most of `client/desktop/src/hosts.ts` (in outline); the bodies of the
  end-to-end specs; the bodies of most module handlers; ADR 0087, 0088
  and 0113 beyond what cites them; how many event kinds ever had a second
  version; whether a folder App's SQL is held to a subset.
- **Counts by regular expression** (§2.6, §7) are ±10 to 15%, and the
  three auditors' counts of file writes differ by their patterns.
- **Open PRs.** 21 were open at the time; only #2424 (ADR 0164, the window
  joins the network) was looked at. A step here may already be in one:
  look before starting, as `AGENTS.md` says.
- **Several engines on one computer**, each under its own OS user: not
  run. That two collide only on the door's port and the address it is
  served on is read from `engine/src/places.rs`, not seen (P2-14).
- **The phone**: `@banda/core` and `@banda/contract` under Hermes, a long
  Task in a WebView, and the keyboard beside one were not tried. What a
  React Native shell costs is not estimated here.
- **Windows and macOS**, and their share of red runs.
- **Banda Cloud's own services** (auth, the directory, relay, push,
  backup) are outside this audit: this page readies the engine and the
  clients for them and designs none.
