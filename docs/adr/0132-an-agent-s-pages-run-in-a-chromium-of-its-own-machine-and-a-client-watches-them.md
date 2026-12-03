---
status: proposed
date: 2026-11-14
---

# An Agent's pages run in a Chromium of its own machine, and a client watches them

_It carries out ADR 0062 decision 12 and the architecture vision's I7. It
amends ADR 0029 decisions 2 and 3 (the tools ask where the tab runs, not
the window) and ADR 0083 decision 4 (the Agents' profile moves to the
Project's machine). It serves [what we build](../what-we-build.md)'s
principle 9, where the work runs makes no difference ("devbox, which has no
window, passes every try of story 1"), and principle 4, close the window
and nothing is lost or stops. The evidence is
[the research](../research/2026-11-14-agent-browser-on-the-host.md)._

Roma, on 2026-11-14 (translated): "An Agent on arc, which I watch from the
Mac, loses its browser as soon as the Mac sleeps or the window is closed.
I need an Agent's browser that lives on its own machine and depends on no
window." ADR 0120's question 3 left this for its own research.

## Where it stands

- **Every browser tool asks the window**, by the kernel's road
  (`apps/browser/engine/src/lib.rs:348-431`), and is refused with "Banda's
  window is not open." when none holds it.
- **Only a window on the Agent's own machine answers.** Electron main holds
  its own engine's road (`client/desktop/src/road.ts:29-40`). An arc
  Agent's tabs open on arc's screen, while arc's window runs; the Mac's
  window never answers for arc. devbox, with no window, gives its Agents
  no browser at all.
- **The driving half is Playwright on a page**, and does not care where the
  page is: `drive.ts`, `hands.ts`, `capture.ts` and the snapshot. What is
  the window's is the edge: per-tab CDP sockets on `webContents.debugger`,
  keys through Electron, native dialogs, session partitions (research,
  section 2).
- **Measured on 2026-11-14:** Chrome for Testing's headless shell renders
  with no display, D-Bus or GPU, and Chromium's sandbox nests inside a
  fence-like namespace on arc. On devbox, Ubuntu's AppArmor rule stops the
  sandbox unless the binary has a profile. A screencast costs almost
  nothing while a page is still and 0.2–3 MB/s while it moves; a typed key
  shows on devbox 52 ms after it left, from a Chromium on arc 36 ms away.
- **T3 Code moved its Agents' browser to the server on 2026-10-06**
  (pingdotgg/t3code#15328): a pinned headless shell downloaded on first
  use, Playwright on the server, a viewer-paced JPEG screencast.

## Decision

1. **A tab runs in one of two places, and an Agent's runs in a Chromium
   of its Project's machine.**

   | | A device's tab | A machine's tab |
   |---|---|---|
   | Runs in | the client's own web view | the machine's Chromium, headless |
   | Seen | as it is, at the device's speed | as a screencast, from any client |
   | Profile | the Person's, this device's | the Project's, on its machine |
   | Lives while | the client is open | the engine runs |
   | Opened by | the Person | an Agent, or the Person |

   - A tab lives where the one who needs it must live. An Agent works
     with every window closed, so `browser_open` opens its tab on the
     machine, whichever window, if any, is open (question 2).
   - The Person's own tabs stay on the device (ADR 0062 decision 12,
     ADR 0101 decision 3): their sign-ins, passkeys, extensions and
     camera are there. A tab the Person lends a Thread stays theirs and
     stays where it is, for Agents of the device's own machine, as
     ADR 0083 decision 4 built it.
   - The Person opens a machine's tab too (question 11): for a page only
     that machine reaches (its `localhost`), to sign in for the
     Project's Agents, or to go on from another device. It is the same
     tab an Agent opens. There is no third kind, a browser of the
     Person's on a machine.
   - A client says in its hello whether it holds device tabs
     (question 13). The window does. The web page, on a phone or in
     someone's browser, cannot put another site inside itself and does
     not: its browser Pane shows machines' tabs alone, and a link opens
     in the device's own browser. A native phone client will hold them
     in the system's web view, by the same contract.
   - There is one Browser App, one Pane kind (`browser.browser`), one tab
     row and one set of tools. Where a tab runs is the tab's, and the
     Pane marks a machine's tab with its machine, as it marks any other
     machine's Pane (ADR 0106 law 5). No second browser, no second door.

2. **The Chromium is Chrome for Testing's headless shell, pinned by each
   Banda release and fetched on first use** (question 1).
   - The engine fetches the zip for its system from
     `storage.googleapis.com/chrome-for-testing-public/<version>/`, checks
     its size and SHA-256 against the pin in the release, and unpacks it
     into the machine's Banda data, beside the engine. Nothing else is
     installed, and Banda ships no browser.
   - A Banda update moves the pin; the next start fetches the new one and
     drops the old. While it fetches, a call is refused in words that say
     how much has come ("Banda is fetching its browser for Agents: 40 of
     122 MB."), so no call waits past a Harness's limit.
   - It runs with Chromium's sandbox, always. Where the system refuses it
     (Ubuntu's AppArmor rule for user namespaces), a call is refused with
     the one command that allows it, `banda browser setup`, which the
     Person runs once in a terminal with `sudo` (question 4). Banda never
     starts it without the sandbox by itself.

3. **A driver beside the engine drives it** (question 3).
   - The browser's engine part starts a driver on the engine's own Node,
     as the Harnesses' ACP adapters run, while any host tab lives. It
     speaks lines of JSON to the engine part: the same requests and
     answers the window's road carries today (`Act`, `Shown`, `ReadTab`,
     `Screenshot`), so the contract does not change.
   - The driver is `drive.ts`, `hands.ts`, `capture.ts` and the snapshot,
     moved out of Electron main into the App's host part. Its `Page` comes
     from Playwright's own launch of the headless shell, over a pipe; no
     debugging port listens.
   - Keys go through Playwright's keyboard: ADR 0029's step 3b amendment
     (keys through Electron) was for a webview in a focused window and
     does not apply to a host tab.
   - Page dialogs come through CDP's `Page.javascriptDialogOpening`; the
     IDs and answers stay ADR 0060's.

4. **A profile per Project, on the Project's machine** (question 5).
   - Every machine's tab of Project P uses one persistent profile, under
     P's data on its machine, as the vision's table says, whoever opened
     the tab (question 12): the Person signs in once in a machine's tab,
     and the Project's Agents go on signed in. It never moves with the
     Project: cookies are secrets.
   - A profile is a folder, so each Project with a host tab has one
     Chromium process. It starts on the first call and quits a minute
     after its last tab closes.
   - Every permission a site asks for is refused: there is no camera,
     location or program to give on a machine. Downloads go to the
     machine's Downloads folder, and the answer names the path.
   - Ad blocking follows `browser.toml`'s `blocker`, with the request
     filter alone, as the Agents' profiles have it now.

5. **The waits live with the tab, in the engine.** ADR 0029 decision 6's
   three waits (Stopped, a new site, handed over) moved into main in steps
   4d to 4f because the tabs lived there. A host tab lives in the engine,
   so its waits do too, and the answer is a command of the browser's
   engine part that needs `Decide`, as the decision first said.
   - Where the Person answers: the tab's pill, in any client that shows
     the tab, and, before a Pane can show it, a card in the Thread with
     the same choices (question 6).
   - `browser.toml`'s `[agents.sites]` is the machine's (ADR 0106
     decision 7) and is read there.

6. **A client watches a host tab as a screencast, and the Person acts in
   it** (question 7).
   - A browser Pane showing a host tab streams it: `browser.watch {tab}`,
     a stream of the browser's engine part, gives JPEG frames from
     `Page.startScreencast`, at the Pane's size times the device's scale.
   - The viewer sets what the page is laid out for: a phone gets the
     page as a phone does (its width, a touch device), and its touches go
     back as touches. With several viewers, the one who acted last sets
     it.
   - The viewer paces it: the engine acks Chromium's frame only once the
     client acked it, one frame in flight, so a slow link gets fewer
     frames, never a queue. Nothing streams while no Pane shows the tab.
   - The Person's pointer, wheel, keys and typed text go back as one act
     each (ADR 0106 law 4), and the driver dispatches them by CDP's
     `Input` domain. A copy in the page goes to the device's clipboard.
   - The Person acting there marks the tab touched, so ADR 0029 decision
     5 holds as it is.
   - Frames travel in the JSON stream as base64 until ADR 0082 decision
     11's binary frames come, which then carry them as they are.

7. **The Visual layout asks the host Chromium** (question 8). `heights` and
   `lay_out` load the Agent's HTML in a context with no profile, at the
   given widths, and answer as the window does now. The window's handlers
   for them go. Frames that size themselves (the vision's V6) may replace
   this later.

## Slices

Each slice is one PR or a few, tried by hand before the next. The first is
for Roma to try within two days.

1. **An Agent browses with no window.** The fetch, the driver, the
   profile, the eight tools routed to it, and the waits in the engine with
   their card in the Thread. No Pane shows a host tab yet: the Person sees
   the work in the tools' answers and in `browser_screenshot`'s pictures in
   the Thread. `browser_handoff` on a host tab is refused in words until
   slice 3 ("Your Person cannot see this tab yet."). _Try:_ on devbox, which
   has no window, after `banda browser setup`, and on arc with its window
   closed: "open the Banda repo's pull requests and tell me the newest
   one's title", then "take a screenshot". The answer and the picture come
   back; the Mac can sleep meanwhile.
2. **A Pane watches.** A browser Pane draws a host tab from its frames, on
   any client: the Mac watches arc's Agent, and the phone's page does,
   laid out for a phone. The tab row marks the machine. Read-only. _Mock first_, with the kit, as AGENTS.md asks.
   _Try:_ the same Thread on arc, its tab opened from the Mac and from a
   second window; close one; the frames stop when no Pane shows it.
3. **The Person acts in it.** Pointer, wheel, keys, text, the clipboard;
   the pill's Stop, the site gate and handoff in the Pane; the Person
   opens a machine's tab themselves ("Open on arc"). _Try:_ arc's
   `localhost` page opened from the Mac and from the phone. An Agent
   hands over "Sign in to GitHub" on arc; Roma signs in from the Mac; the
   Agent goes on; the sign-in holds in the Project's next Thread.
4. **One road for every Agent tab.** Agents' tabs of a Project on the
   window's own machine run in the host Chromium too. The window's Agents'
   partitions and the Agents' use of its per-tab sockets go; lends stay.
5. **The Visual layout on the host** (decision 7).
6. **Later**, each an issue: binary frames; a credential broker beyond
   the Person's own sign-in (question 9); lending a device's tab to
   another machine's Agent; a Person's own program on a host tab through a
   CDP endpoint; `browser_close` if question 10 says so; the list of the
   Person's device tabs as data, so a tab open on the Mac is offered on
   the phone and opens there in its own web view; a machine's port
   forwarded through its door, so its `localhost` opens in a device's tab
   too.

## Questions for Roma

Each with the recommended answer first.

1. **Which Chromium?**
   - **A (recommended).** Chrome for Testing's headless shell, pinned per
     release, fetched on first use: about 120 MB once per machine, no
     display, the same on Linux, macOS, Windows and arm64.
   - B. Chrome for Testing's full Chrome, headless: real Chrome and
     extensions; 190–200 MB and about twice the memory.
   - C. The system's Chromium or Chrome: nothing to fetch where one is,
     but absent on devbox and most servers, and different on each.
   - D. Electron's, from the window's app: absent where only the engine
     runs, which is the case this is for.
2. **On the window's own machine, where do the Agents' tabs run?**
   - **A (recommended).** In the host Chromium too: one road for every
     Agent tab (slice 4), and the window keeps only the Person's tabs and
     lends.
   - B. In the window's webview as now when a window is there, and in the
     host Chromium when none is (T3 Code's way): no frames on loopback,
     two implementations of an Agent's tab.
3. **Who drives it?**
   - **A (recommended).** A driver on the engine's Node, made of today's
     driving code.
   - B. The engine itself in Rust over CDP: Playwright's snapshot and
     actions written again.
   - C. Playwright MCP: a second set of tools and rules.
4. **Where the system blocks Chromium's sandbox (devbox):**
   - **A (recommended).** Refuse, and give `banda browser setup`, which
     writes an AppArmor profile with `userns` for the shell's path, once,
     with `sudo`.
   - B. Start it without the sandbox by itself.
   - C. A setting that turns the sandbox off, the Person's to set.
5. **Whose profile?**
   - **A (recommended).** One per Project, on its machine: an Agent signs
     in once for its Project.
   - B. One per machine: all Projects share sign-ins.
   - C. One per Thread: every Thread signs in again.
6. **Before a Pane can show a host tab (slice 1), where does the Person
   answer "Let this Thread use github.com?"**
   - **A (recommended).** A card in the Thread, Once, Always, Deny, as the
     pill offers.
   - B. Only `browser.toml`'s `[agents.sites]`, by hand, until slice 2.
7. **How does the Person see it?**
   - **A (recommended).** A JPEG screencast, paced by the viewer, only
     while a Pane shows the tab.
   - B. WebRTC video of a browser with a display: cheaper in motion, much
     more machinery.
   - C. Screenshots only: not live, nothing to act in.
8. **The Visual layout (E13)?**
   - **A (recommended).** The host Chromium measures it, as slice 5; V6
     may replace it.
   - B. Wait for V6, frames that size themselves.
9. **A credential broker in the first slices?**
   - **A (recommended).** No: the Person signs in inside the Agent's tab
     (handoff, slice 3). Copying a site's cookies from the Person's
     profile, or a password manager filling a field, come when asked.
   - B. Copy one site's sign-in from the Person's profile into the
     Project's, in slice 3.
10. **When does a host tab close?** It has no Pane that the Person
    closes, unless one shows it.
    - **A (recommended).** When the Person closes it in a Pane, or the
      Agent closes it: `browser_close {tab}` joins the tools. All go when
      the engine restarts; the profile keeps the sign-ins.
    - B. Also when its Thread is done (settled).
    - C. Only when the engine restarts.

11. **Does the Person open a machine's tab?**
    - **A (recommended).** Yes, the same tab an Agent opens (decision 1).
    - B. No: only Agents open them, and the Person only watches and acts.
12. **Which profile has a machine's tab the Person opened?**
    - **A (recommended).** The Project's, shared with its Agents: signing
      in there is how an Agent gets a sign-in (question 9).
    - B. One of the Person's own on that machine, apart from the Agents'.
13. **The phone's page, before a native client: no tabs of its own?**
    - **A (recommended).** None: machines' tabs alone, and a link opens
      in the phone's browser.
    - B. Wait with the phone's browser Pane for the native client.

## Roma's calls (2026-11-20)

- **The model of decision 1, one tab and two places, with the Person's
  browser on the device by default: yes.**
- **Questions 11, 12 and 13: A, as recommended.** Question 12 settles
  question 5 (a profile per Project) and question 9 (no broker).
- **Question 2: A**, to be looked at once more before slice 4, when the
  screencast has been seen in slices 2 and 3.
- **Questions 1, 3, 4, 6, 7, 8 and 10: A, as recommended.** For
  question 10, tabs an Agent forgot hold a Project's Chromium until the
  engine restarts; closing idle ones is an issue for later.

## Consequences

- The phone's page and a browser on someone else's computer show
  machines' tabs alone, so the Person's sign-ins never settle there.
- An Agent keeps its browser with every window closed, on any machine
  where the engine runs, and devbox's Agents get one.
- The window loses the Agents' half of the browser's desktop part once
  slice 4 lands, and keeps the Person's tabs, extensions and lends.
- A machine fetches about 120 MB on the first browser call, and each
  Project with an open Agent tab holds one Chromium process.
- A Person watching a page that keeps moving spends megabytes a second on
  the link while the Pane shows it.
- Ubuntu machines need one `sudo` command before their Agents browse.
- Not tried before this ADR: macOS and Windows, a Mac with its lid closed,
  Ghostery's Playwright package, Banda's own fence.

## As built

### The Chromium is fetched (slice 1, step 1)

- **The pin** is `apps/browser/engine/chromium.json`: Chrome for Testing
  156.0.8078.4, the version `playwright-core` 1.64.1 is made for, with each
  system's zip by its size and SHA-256 (linux64, linux-arm64, mac-arm64,
  mac-x64, win64).
- **The fetch** (`apps/browser/engine/src/chromium.rs`) puts it in
  `<data>/browser/<version>/`, whole or not at all, and drops other
  versions. `Chromium::ready` is what a tool will ask: while the program is
  not there it starts the fetch and refuses with how much has come.
- **`banda browser setup`** fetches it ahead of an Agent's first call and,
  where `apparmor_restrict_unprivileged_userns` is 1 and the profile is not
  there, writes `/etc/apparmor.d/<banda's folder>-browser` with `sudo` and
  loads it. The profile names the program under any version, so it is
  written once. Without it `Chromium::ready` refuses with the command.
- **Tried:** the fetch on devbox (126 MB in 12 s, the program says its
  version), and Playwright driving it over a pipe on Node 24 and on
  Electron 45 as Node. **Not tried:** the profile itself, which needs
  `sudo`; macOS and Windows.
- **Not yet:** nothing calls `ready`. The tools still ask the window.

### The driver (slice 1, step 2)

- **The program** is `apps/browser/driver` (`@banda/browser-driver`), a
  host package as the adapters are: `node dist/browser-driver.mjs
  --chromium <headless shell> [--first-tab <n>]`. A request is a line of
  JSON on its input, `{"id", "method", "params"}`, and its answer a line on
  its output, `{"id", "ok"}` or `{"id", "refused": {"code", "message"}}`,
  by the engine's codes. Its methods are `open`, `navigate`, `snapshot`,
  `screenshot`, `act`, `wait_for`, `tabs`, `where` and `close`. Calls on
  one tab run in the order they came, but `close`, which ends what waits
  in its tab. Its input closing closes every Chromium, and it ends.
- **One home for the hands.** What they do in a page (`hands.ts`,
  `page.ts`, `capture.ts`, and a dialog's answer in `dialogs.ts`) lives in
  the driver's package, and the window's main process takes it from there.
  What only one of them has is given: the keyboard (Electron's in the
  window, Playwright's in the driver), the tab's dialogs, its history, and
  how its picture is bounded. It refuses with a plain `Refusal`, which
  main turns into its `Refused` in `apps/browser/desktop/src/refused.ts`.
- **A Chromium per profile folder**, started by
  `launchPersistentContext` with the sandbox on, over a pipe, at 1280 by
  800, with no permission granted; it quits a minute after its last tab
  closed. A download is saved in the folder `open` named, under a name no
  file there has, and the answer names its path. A page dialog is held
  through Playwright's `dialog` event, which is CDP's
  `Page.javascriptDialogOpening`.
- **The sandbox** is always on in the program: no argument and no
  variable turns it off, and a test holds that
  (`architecture.test.ts`). The library's `sandbox` option is for the
  tests on a real Chromium alone, on a system that refuses it.
- **Playwright is beside the file, not in it**: `dist/node_modules/
  playwright-core`, whole. It reads its own `package.json` and
  `browsers.json` from its folder as it loads, so esbuild cannot take it
  in.
- **Tried:** the tests on Chrome for Testing 156 on devbox, with
  `BANDA_CHROMIUM` naming it and its sandbox off, as devbox refuses it;
  the built program started from a folder outside the checkout, as far as
  Chromium's refusal of its sandbox. **Not tried:** the program with the
  sandbox on; macOS and Windows.
- **Not yet:** nothing starts it. No site gate, waits, handoff, blocker or
  Person's touch: those are the engine's, in the next steps.

### The tools reach it (slice 1, step 3a)

- **Where a tab opens.** `browser_open` asks the window while one is open
  on the machine, as before, and opens a machine's tab through the driver
  when none is. A tab stays where it opened: each later call on its id
  asks the place that holds it. One road for every Agent tab is slice 4.
- **The engine keeps the machine's tabs** (`apps/browser/engine/src/
  machine.rs`): which ids they are, and each one's Project. It learns them
  from `open`'s answer, from the tabs an answer says a page opened, and
  from the driver's list of a Project's profile. It forgets one the driver
  answers `not_found` for, and all of them when the driver ends. A call
  on a machine's tab of another Project is refused as a tab there is not
  (ADR 0083, decision 4), and so is a call on a tab that is no machine's
  while no window is open, which before heard "Banda's window is not
  open."
- **Their ids** start at 100001, far above the window's, which count its
  pages from 1. A driver started again counts on above the highest id the
  engine heard of, so none comes twice while the engine runs.
- **`browser_tabs`** lists the window's tabs, none with no window, then the
  machine's tabs of the call's Project. It starts no driver.
- **The profile** of a Project is `browser/profile` under its data on the
  machine. Downloads go to the Downloads folder the system names, else
  `Downloads` in the home (the `dirs` crate, as Files' places).
- **The driver's process** (`driver.rs`) starts on the first `browser_open`
  with no window, on the Node the engine found for what Banda carries
  (`HostContext::node`), with `ELECTRON_RUN_AS_NODE` when that is an
  Electron, on the host, and is killed when the engine lets go of it. One
  serves every Project. Its folder is the one `BANDA_BROWSER_DRIVER`
  names, else `browser-driver` beside the engine's program, else, in a
  build from a checkout, `apps/browser/driver/dist`. With no folder that
  has `browser-driver.mjs`, or no Node, the call is refused: "This Banda
  does not carry its browser for Agents yet." Then `Chromium::ready` is
  asked, so a Banda with no driver fetches no Chromium.
- **A driver that ends** refuses what waited for it: an action or a move
  with `may_have_run`, a read with `conflict`, as it did nothing. Its tabs
  are forgotten, and the next `browser_open` starts another. A call the
  driver does not answer in the window's time for it is refused with
  `may_have_run`, in the window's words with "Banda's browser".
- **What the window checks, the engine checks for a machine's tab**, in
  the window's words: the tools' switch, the screenshots' switch, and the
  rule of `[agents.sites]` for the site of the page the tab is at, which
  the driver's `where` says. `browser.toml` is read at each call, as the
  Tiling's file is. A site is found as the window finds it, with the
  `psl` crate, the Public Suffix List compiled in, private part included;
  the test names the addresses `tldts` was asked too. `browser_open` and
  `browser_navigate` are not gated, as in the window. A picture is checked
  again once taken, by the address it shows.
- **A site with no rule is refused**, where the window asks on the tab:
  "Tab 100001 is on github.com, which you may not use yet. Your Person
  allows it in Settings → Browser, or with `banda settings set
  browser.toml 'agents.sites."github.com"' allow`: tell them why you need
  it." It is one arm of `Machine::gated`, which the card's wait takes
  (step 4, below: now only a pass that names no Thread hears it).
- **`browser_handoff` on a machine's tab** is refused: "Your Person cannot
  see this tab yet. Say what you need from them in your message instead."
- **Tried:** the engine's tests, with a driver of their own that speaks
  the lines and has no Chromium: each bullet above. On devbox the real
  driver, started by the engine part's own road, launched Chrome for
  Testing 156, which stopped at its sandbox, as devbox refuses it to that
  program (the test `live_…`, by hand). `banda settings set` with the
  key the refusal names. **Not tried:** a real page read through the
  engine; an Electron as the Node; a packed Banda; macOS and Windows.
- **Not yet:**
  - Packaging: no packed Banda carries the driver, so each refuses
    (step 3b, below, carries it).
  - The blocker of ads for a machine's tab (decision 4).
  - The driver stopping when no machine's tab lives (decision 3): it runs
    until the engine stops. Each Project's Chromium quits a minute after
    its last tab closed.
  - Closing a tab no call came for, and `browser_close` (question 10).
  - A tab a page opened by itself is known once an answer or
    `browser_tabs` names it.
  - Where the fence holds, the driver runs on the host, on the Node the
    engine found. One on the PATH that is not root's is run there as it
    is: to be looked at with the fence (ADR 0083).

### Every Banda carries the driver (slice 1, step 3b)

- **Where.** `browser-driver/` beside the engine's program, as
  `adapters/` is: `browser-driver.mjs` and `node_modules/playwright-core`,
  whole, real files with no links. In the app's `resources`
  (`electron-builder.config.mjs`), on Linux, macOS and Windows; in the
  engine's bundle (`scripts/engine.mjs`), which a machine with no window
  installs (`scripts/install.sh`) and each engine takes to update itself;
  and in the window's own copy of the engine, `<data>/engine/<version>/`
  (`program.ts`'s `BESIDE`).
- **Built with the window**: `client/desktop/build.mjs` imports the
  driver's `build.mjs`, as it does the adapters', so a checkout's trial
  has it too.
- **electron-builder leaves out a `node_modules` at the top of a folder
  it copies** into the resources, with no warning: the first pack carried
  the driver with no Playwright. So the config names that folder as a
  resource of its own, and `scripts/package.sh` refuses an app without
  `browser-driver/node_modules/playwright-core/package.json`.
- **What is checked where.** What we build must have it: `package.sh`
  (the app's resources), `engine.mjs` (the bundle's list), the Windows
  run's two lists (the install, and the engine's copy), and
  `packed.test.ts`, which holds the window's copy to every file of the
  bundle. What takes a Banda built before this does not ask for it:
  `take.rs` takes a bundle without it (a test holds that), `program.ts`
  copies it only when the app has it, and `install.sh` installs an older
  release with a `warning` line, as it does for one with no Node. Such an
  engine refuses the browser's tools, as before.
- **Its license** was counted already: `playwright-core` is the window's
  dependency too, so `scripts/licenses.mjs` names it (Apache-2.0).
- **What it weighs:** 11.7 MB in 112 files; 2.9 MB of the engine's
  bundle, gzip'd (133 MB with it). The window keeps its own Playwright in
  `app.asar`: one for both is slice 4's.
- **Tried,** on devbox: `scripts/package.sh local`, whose app's
  `resources/browser-driver` is file for file the driver's `dist`; the
  driver started from the packed resources, and from the unpacked bundle
  on the bundle's own Node, answered a method it does not have with
  `invalid` and ended 0 as its input closed, so Playwright loads from the
  carried folder; the window's copy of the packed engine
  (`packed.test.ts`). **Not tried:** the macOS and Windows packs, and the
  Windows run's lists, which only their runners run; a real page through a
  packed Banda's engine; `install.sh` against a release, as none carries
  the driver yet.

### The Task asks for a site (slice 1, step 4)

- **The road is general, by Roma's call on 2026-11-30:** an App asks the
  Person a question in a Task and hears the answer, through facts, the
  one road an App has to another (`[needs.listens]`). So the answer is
  not a command of the browser's engine part, as decision 5 says: it is
  `agents.answer`, which needs `Decide`, as for any Question.
  - `<app>.asked` `{ thread, ask, title, note?, choices }`, about the
    Task, with what else the App keeps there, as the browser its `site`.
    The Tasks' App writes an ordinary Question, whose item takes
    `ask` as its ID, marked with the App's id (`app`) and its quiet line
    (`note`), in the turn that runs or the latest
    (`apps/agents/engine/src/asks.rs`).
  - `question.answered { item, choice }` and `question.closed { item }`,
    which the asking App hears, and knows as its own by the ID.
  - `<app>.heard` `{ thread, ask, says }`, once the App acted, its author
    the Person who answered: `says` goes to the Task's Agent as their
    message, which starts its next turn. So the rule holds before the
    Agent tries again.
- **An App's Question differs from a Harness's** in this alone: no
  answer is handed to a Harness, the end of its turn does not close it,
  the engine never answers it by the Task's mode, and a message the
  Person writes meanwhile does not say no to it.
- **The browser asks** (`apps/browser/engine/src/asks.rs`) from
  `Machine::gated`, for a site with no rule, once for each Agent and
  site while its Question waits, and refuses the call at once: "Tab
  100001 is on github.com, which you may not use yet: Banda asked your
  Person in your Task. End your turn, and their message says what they
  chose." Nothing waits in a call, as in the window. The Question: "Let
  this Task use github.com in its browser on devbox?", with "Once is for
  this Task, until Banda restarts. Always and Deny are for every Agent on
  devbox.", and Once, Always, Deny. A pass that names no Thread has none
  to ask in, and hears step 3a's words.
- **The answer.** `browser.toml`'s rule says first, then what the Person
  answered that Agent since the engine started. Once is kept in memory,
  by Agent and site, as the window keeps it. Always and Deny are written
  to the machine's `browser.toml` as `agents.sites."<site>"`, by the one
  writer of the settings files, which the engine hands the part
  (`Browser::written_by`), and kept in memory too. The Agent is told in
  the window's words: "github.com: allowed once. Carry on.", "… always
  allowed. Carry on.", "… denied. Carry on without it."
- **The drawer** shows an App's Question in its own words, the note as a
  quiet line under them, and folds it to its answer and the words: "Once:
  Let this Task use github.com…".
- **Tried:** the engine's tests of each part, with the driver of step 3a
  and a Tasks' App of the browser's tests' own; the Tasks' tests with the
  fake agent. On devbox, by hand, a served engine with no window, the
  fake agent and step 3a's driver, its Chromium named and never run, as
  devbox refuses it its sandbox: `browser_open` and `browser_snapshot`
  under a Task's pass asked in the Task, and Once pressed in a trial's
  window, after the engine started again, sent the Agent its message.
  **Not tried:** a real Harness; a real page; Always and Deny in a
  window.
- **Not yet:**
  - Which Questions wait is kept in memory. After the engine restarts,
    one that still waits keeps its answer's effect, as the browser knows
    it by its `browser.asked` in the log, but the Agent's next call on
    the site before that answer asks a second one.
  - Nothing closes a Question whose Agent no longer needs the site.

### The window sets it up too (2026-12-01)

_Roma's call on 2026-12-01. It amends question 4's answer and decision
2's last point: the Person no longer needs a terminal to let an Agent's
browser run on Ubuntu._

- **The setup is steps the engine runs**, in the shape of a Harness's and
  in the same sheet (ADR 0140, decisions 2 and 7 to 9;
  `apps/browser/engine/src/setup.rs`): `browser.setup`,
  `browser.setup_start`, `browser.setup_watch` and `browser.setup_cancel`.
  Its steps are **Allow**, only where the system keeps Chromium's sandbox
  from the program, and **Download**. One setup at a time; it goes on
  with no window watching; a step is done when the engine finds it so.
- **Allow asks in the system's own password dialog**, through `pkexec`,
  as Git's install step does. Banda never sees the password. All that
  runs as root is one fixed line of shell, `/bin/sh -c`, which writes the
  profile's text to its file under `/etc/apparmor.d` and loads it with
  `/usr/sbin/apparmor_parser -r`. The text, the file and the parser come
  to it as arguments, so nothing the Person's account or an Agent could
  rewrite is read between the dialog and the run, and nothing is quoted:
  a data folder whose path has more than letters, digits, `/ . _ - +` or
  a space is refused. `pkexec` is found as the engine's own programs are
  (`host::own`), and asks on no terminal (`--disable-internal-agent`).
- **A machine with no screen session shows no dialog**, as devbox: the
  step stops with "Ubuntu showed no password window: this computer has no
  screen session.", and under Details "Run this in a terminal on devbox,
  then try again:", `banda browser setup`. The command stays as it was,
  with `sudo`, for such a machine. A dialog the Person closed says so.
- **A Task asks for it** on the road of step 4: an Agent's call that
  needs the Chromium, on a machine where Allow is not done, is refused at
  once, and its Task asks "Set up the browser for this Task's Agent on
  devbox?", Set up or Not now. Set up runs the setup on that machine,
  and the Agent hears "Banda's browser is ready. Carry on." once it is,
  or why it stopped; Not now, "Not now: carry on without Banda's
  browser." A Task is asked once until the engine restarts. A machine
  that needs no Allow asks nothing: the first call starts the fetch, as
  before. A pass that names no Thread hears the command, as before.
- **Settings → Browser has its row**, "Browser for Agents", with the one
  button that opens the sheet, for the machine picked under "Settings
  for".
- **The four methods are a Project's, and the setup is the machine's.**
  The browser's engine part is a Project's module, so its methods need a
  Project, and every Project of a machine answers the same. The row asks
  through whichever Project the machine has, and shows nothing on a
  machine with none. A module of a Project with methods of the machine
  is the kernel's to give.
- **Tried:** the engine's tests with a stand-in for `pkexec`: allowed,
  then the download, then ready; no dialog; a dialog closed; stopped; a
  system with one step; the Task's road. On devbox, which has no
  `pkexec` and no screen session, a trial's window: the row, the sheet,
  and Set up stopping with the command. **Not tried:** the real dialog,
  on an Ubuntu with a screen; the Task's Question in a window; a real
  Harness.

### A watch is a stream (slice 2, part a)

_The engine and the driver alone. The Pane that draws it is part b._

- **`browser.watch {tab, width, height, scale, phone}`** is a stream of
  the browser's engine part (`apps/browser/engine/src/watching.rs`), which
  needs `Read`. It says, each as one `Watched` by its `kind`:
  - `page {url, title}`: where the page is, first and as it changes;
  - `state {driver, asks}`: the Agent whose call came to the tab last,
    its step in the window's words ("Reading the page") and where its
    hands went; and the site that Agent's Task asks the Person for, when
    it is this page's (step 4's Question);
  - `frame {watch, frame, data, width, height}`: the page's picture, a
    JPEG in base64, `width` by `height` of the page's CSS pixels;
  - `ended {why, message}`: `closed`, the tab closed, or `stopped`, the
    machine's browser did, in the words of step 3a. The stream ends
    after it.
- **A stream has no way back**: the kernel's is pieces one way
  (`kernel/src/api.rs`, `hear`), which waits only for the socket's write.
  So the ack is a call, `browser.watched {tab, watch, frame}`, with the
  two numbers the frame named.
- **The pacing rule.** A watcher has one frame in flight, and gets the
  next, the latest there is then, once it acked that one: a slow link
  misses frames, and none waits in a queue. One screencast feeds every
  watcher of a tab. Chromium is acked once any watcher acked the frame,
  so the fastest sets how many frames Chromium makes and a slow one holds
  up no other; and at most 30 times a second, which a moving page went
  twice past, to no one's gain. The screencast starts with a tab's first
  watcher and stops with its last: nothing runs while no Pane watches.
- **The layout rule** (Roma's call of 2026-12-01, which settles decision
  6's "the one who acted last" while nobody acts): **the Pane shown last
  sets it.** `watch` carries the Pane's size, its screen's scale and
  whether it is a phone's, and the page is laid out for the watch that
  began last. Other watchers get the same picture and fit it themselves.
  When that watcher goes and others still watch, the page is laid out
  for the one of them that began last: a desktop's Pane does not keep a
  phone's page once the phone went, which it did until its own size
  changed. With no watcher left it stays as it is: a page does not flip
  back. A tab no Pane ever watched is 1280 by 800, as slice 1 opened it,
  and each new tab opens so.
  - A phone's page is a phone's: its width and height, its scale, a
    mobile viewport and touch (`Emulation.setDeviceMetricsOverride` with
    `mobile`, `Emulation.setTouchEmulationEnabled`), after Playwright's
    own `setViewportSize`, so what Playwright knows of the viewport
    stays true. The user agent stays Chromium's own: a site that picks
    its layout by it serves the desktop's, and a sign-in is not shown a
    browser that changes under it.
  - A Pane longer than 1280 CSS pixels has its page laid out smaller, in
    the Pane's shape, and shows it larger: so an Agent's
    `browser_screenshot` keeps its bound of 1280, and a moving frame its
    weight.
  - An Agent's call depends on no size: the hands find an element, bring
    it into view and check what is under the point before they act.
- **Chromium's screencast pictures a page at one pixel a CSS pixel**,
  whatever scale the page is laid out for: the scale it uses is its
  screen's, and a headless one's is 1. So decision 6's "at the Pane's
  size times the device's scale" holds for a page that is still: 250 ms
  after its last frame, a watcher with a finer screen gets one picture
  more from `Page.captureScreenshot`, at the scale, up to 1920 pixels on
  the longer side. Taking it makes Chromium send two frames of its own,
  which the driver holds back. A page that shows a dialog is not
  pictured so: the capture would wait for the dialog's answer.
- **The driver's part** (`apps/browser/driver/src/watch.ts`): the requests
  `watch {tab, watch, width, height, scale, phone}`, where the engine
  gives the watch its id, `watched {tab, watch, frame}` and `unwatch
  {watch}`; and a line with no `id`, `{"watch", "event"}`, for what a
  watch is told. The words for a step moved to the driver's package
  (`steps.ts`) from the window's main process, which takes them from
  there. A call says `agent: true` when an Agent's, and only such a call
  shows as driving. While a Pane watches, an Agent's hands point before
  they act, and wait 300 ms for the cursor, as in the window.
- **Who watches.** The Person alone: an Agent has `browser_screenshot`,
  and its `watch` is refused, "Only your Person watches a tab.
  browser_screenshot shows you its page." No site's rule applies, and
  neither switch of `browser.toml`'s `[agents]`: those are for Agents. A
  machine's tab of another Project is a tab there is not; a window's tab
  is refused, "Tab 7 is in the window: it shows itself."
- **A watch ends as its stream is dropped**: the engine tells the driver
  `unwatch`. Closing a Pane's tab only stops watching, and the machine's
  tab lives on: nothing here closes one.
- **`browser.tabs` says where each tab is**: `place`, `window` or
  `machine`, which the engine sets, so a Pane marks the machine without
  reading a tab's id.
- **Measured** on devbox, Chrome for Testing 156 with its sandbox on,
  through the built driver, a watcher beside it that acks at once, on a
  page of cards with text:

  | | A frame | Moving, 30 a second | Still |
  |---|---|---|---|
  | 1280 by 800 at 1 | 72–76 KB | 3.0 MB/s on the line, 62% of a core | one frame, then nothing: 0% |
  | 1280 by 800 at 2 | 76 KB moving, 160 KB sharp (1920 by 1200) | 3.0 MB/s, 62% | two frames: 1% |
  | A phone, 390 by 844 at 3 | 37 KB moving, 150 KB sharp (887 by 1920) | 1.5 MB/s, 23% | two frames: 1% |

  The first frame came 65 to 95 ms after `watch`. A watcher that took
  100 ms a frame got 10 a second, 1.0 MB/s, 33% of a core. Unwatched, a
  page that moves cost nothing. JPEG quality is 60 for a moving frame (80
  KB at 1280 by 800; 73 at 50, 105 at 80) and 80 for a sharp one.
- **Tried:** the driver's tests on that Chromium, sandbox on: a still
  page's frame at once and no other; no frame before the ack; two
  watchers; a phone's layout, across a navigation, another site and a
  reload, and after its watcher went; the hands acting while the layout
  changed under them twelve times; who drives, its step and its cursor;
  a new title; the tab closing. The engine's tests with their own
  driver: the events as the contract's types, the refusals, a dropped
  stream, a driver that ended, the Question's site. By hand, the engine
  part with the real driver and Chromium (the test `live_…`).
  **Not tried:** a real link between two machines; a client; macOS and
  Windows.
- **Not yet:**
  - Who drives stays after the Agent's turn ended: the engine part
    hears of no turn. The Pane knows which Agents work, as the window's
    does (`apps/browser/pane/src/threads.ts`), and hides the pill then.
  - The Person acting, Stop on the pill, the site's answer on the pill,
    handoff, "Open on arc" and closing a machine's tab: slice 3.
  - A page with no `<meta name="viewport">`, watched from a phone, is
    laid out 980 wide and shown smaller, as a phone does: the cursor's
    place is in that page's pixels, not the frame's.
  - A script that sets the title while nothing on the page moves is
    told with the next frame.
  - Binary frames (decision 6's last point): a frame is base64 in JSON,
    a third heavier than its JPEG.

### A Pane watches (slice 2, part b)

_The browser Pane draws a machine's tab from its frames, on the desktop
window and on the web client, to look at only. Roma's picks of
2026-12-01 on the mock are named by their numbers there._

- **A tab of a browser Pane may be a machine's**: it names the tab it
  watches, `machine`, by its id as `browser.tabs` lists it, in the
  Pane's args beside its last address and title
  (`apps/browser/pane/src/tabs.ts`). So it comes back with the window. A
  tab its machine has no more, as after its engine restarted, is
  refused `not_found`, and says it closed.
- **The Pane reaches the Project's machine through the session it is
  given**, as every Pane does: `browser.watch`, `browser.watched` and
  `browser.tabs` go to the machine that has the Pane's Project. For
  that the kind opens on another machine's Project (`elsewhere`), but
  only while all its tabs are that machine's: a Pane with a tab of this
  device does not, so New Pane on arc still offers no browser, and an
  arc Agent's `open_pane` still loads no page on the Mac. In such a Pane
  no tab of the device is opened or lent. `PaneKind.elsewhere` takes a
  function of the args for it.
- **The watch** (`watching.ts`, `use-watch.ts`): one stream while the
  Pane shows the tab, none otherwise, by its Tile's Configure: hidden,
  as on another workspace, behind another tab of a Deck, or with the
  window away, it is dropped, and the last picture stays as it is. A
  new size opens another once it rested 250 ms, and drops the old one
  then. It sends its page area, the screen's scale, and `phone` in the
  phone's form. Each frame is drawn into an image, outside React, and
  acked once decoded. Any picture is fitted whole and centred, never
  stretched. Only the shown tab of a Pane is watched.
- **Pick 1, the machine's mark, B**: its icon on the tab, its name in
  the tab's tooltip ("… · on arc"), and its icon and name once at the
  address's end, where a tab of the Person's has its lend. This
  machine's tabs are marked too: a machine's tab is no window's.
- **Pick 2, no Stop**: the pill has the Task's mark, its title, which
  goes to the Task, and the step. It shows, with the glow and the
  cursor, only while the turn the Task ran at the Agent's last step
  still runs, as the window lists it (`drives`). The tab's own mark of
  an Agent stops nothing either.
- **Pick 3, a click**: "You can watch this tab. Acting in it comes
  later.", for 3 s, where the pill is. Nothing reaches the page, by
  pointer, wheel or key (pick 7).
- **Pick 4, how it appears**: Threads has a Slot on a tool call's line,
  `thread.call`, which gives the Thread and what the call answered; the
  browser fills it (`WatchCall.tsx`). It knows its own tool's answer,
  "Opened tab 100001.", and offers **Watch** while `browser.tabs` of
  that machine still lists the tab: under the pointer on the desktop,
  always on a phone. While the call's turn runs and its line is drawn,
  so while the Task shows, the tab appears by itself, once in a
  window's run, beside the Task by the rule a window's tab an Agent
  opens goes by (`placing.ts`), and the Person's Pane keeps the focus.
  On a phone it does not: Watch opens it there, the whole screen.
- **Pick 5, the layout** is the engine's rule; the Pane only says what
  it is, and fits what it gets.
- **Pick 6, the close button** takes the tab out of the Pane, "Stop
  watching": the tab lives on its machine, and Watch brings it back.
- **The states**: "Getting the page from arc" before the first frame;
  "This tab was closed on arc." and "The browser on arc stopped, and
  this tab closed with it.", each with Close tab; a refusal in the
  machine's own words; while the machine is away, the Frame's pill, and
  the last picture dimmed. "Asks to use github.com", ringed, with
  Answer in the Task, while the Task asks for the page's site.
- **A machine's tab has** no back, forward or reload, an address shown
  whole and only read, no lend and no extensions' buttons.
- **On a phone** the Pane's row is the way back, the address, the
  machine's mark and, with more than one, how many tabs the machine has
  for the Project: no tabs of its own. A tab of the device there still
  says "The browser shows pages in Banda's desktop window only."
- **A header a Pane draws itself has the Slot's start too**: the
  Frame gives it to `PaneHeader`, so a phone's way back stands in the
  browser's own row.
- **The Agent is told the truth**: `browser_open`'s words and the skill
  say the Person can watch a machine's tab and cannot act in it yet;
  `browser_handoff` there is still refused, "Your Person can watch this
  tab, and cannot act in it yet. Say what you need from them in your
  message instead."
- **The Chromium's folder is named whole, links followed**
  (`chromium.rs`): AppArmor knows the program by where it really is, so
  the profile names that path. A trial or a test links its `browser`
  folder to one the system allows.
- **Measured** on devbox, a page that moves, watched in a trial's
  window: 123 frames in 5 s, and nothing else in the Pane's Tile
  changed.
- **Tried:** the unit tests of the fit, the watch's life with a stream
  of the test's own, the tab row's model and the words; the Pane kit;
  `browser-watch.spec.ts`, the window watching a tab arc's Agent opened
  on arc, on Chrome for Testing 156 with its sandbox, where
  `BANDA_CHROMIUM` names it: by itself beside the Task, the frames,
  arc's mark, the pill, a click, the acks, the close button, nothing
  streaming meanwhile, Watch. By hand in a trial on devbox, its engine
  started alone, the real page of Banda's pull requests: the window at
  1440 and 728, light, and the web client as a phone at the engine's
  door. **Not tried:** a real link between two machines; a real
  Harness, whose call's line the Slot reads; macOS and Windows; a real
  phone.
- **Found, not fixed:** after a phone watched and went, a Pane that
  opens a watch of the very size the page had before the phone keeps
  getting the phone's layout until its size changes. The Pane asked
  with the right size; the cause is in the engine or the driver.
- **Not yet:**
  - A tab's id comes again after its machine's engine restarted: a
    Pane or a line that kept one may then show another tab of the
    Project.
  - A tab the Person stopped watching appears by itself once more
    after the window is reloaded while its call's turn still runs.
  - A Task scrolled away from its call's line as the tab opens gets no
    Pane by itself; Watch is on the line.
  - The picture of a tab not shown is not kept: a tab shown again says
    "Getting the page" until its first frame.
  - Each Watch on a phone opens a Pane of its own, which its way back
    closes.
  - Slice 3: the Person acting, Stop, the site's answer on the pill,
    handoff, "Open on arc", closing a machine's tab.

### The Person acts (slice 3, part a)

_The engine and the driver alone, by Roma's picks of 2026-12-02 on the
mock. The Pane that sends the acts and draws the waits is part b. All of
it adds to the contract: a Pane of part 2b on an older or a newer machine
works as before._

- **`browser.input {tab, watch, inputs}`** is what the Person did over
  the page's picture, in order (`apps/browser/engine/src/acting.rs`).
  An `Input` is one of, by its `kind`, with a place in the page's CSS
  pixels, as a frame's `width` and `height` are, and `mods` in CDP's
  bits (Alt 1, Ctrl 2, Meta 4, Shift 8):
  - `pointer {what, x, y, button, buttons, count, mods}`: `move`,
    `down` or `up`;
  - `wheel {x, y, dx, dy, mods}`;
  - `key {what, key, code, mods, repeat}`: `down` or `up`, `key` and
    `code` as DOM's `KeyboardEvent` has them;
  - `text {text}`: typed, pasted or composed text, put in at the caret;
  - `touch {what, points}`: `start`, `move`, `end` or `cancel`, and the
    fingers on the page after it, each `{id, x, y}`, as DOM's
    `TouchEvent.touches`: none once the last one lifted.

  `watch` is the Pane's own watch of the tab. It answers nothing. Only
  the Person acts so: an Agent is refused, "Only your Person acts in a
  tab from their Pane. browser_act acts in it for you." No site's rule
  applies and neither switch of `browser.toml`'s `[agents]`. It needs
  `Write`, not `watch`'s `Read`: a call that needs `Read` is a read,
  which a client may send late and again (ADR 0106, law 4), and an act
  is sent once.
- **The driver does each by CDP's `Input` domain**, on the tab's own
  session (`apps/browser/driver/src/input.ts`), in an order of the
  tab's own that is not the tab's turn: an Agent's `browser_wait_for`
  may hold that for a minute. Nothing locks, and both may act.
  - A key goes by Windows' code for it, which Chromium takes a key by:
    from its name, or from where it is on the keyboard. A key that
    types sends its text itself, as `keyDown` with `text`: one whose
    `key` is one character, and Enter, unless Ctrl or Meta is held.
  - A batch has 256 inputs at most, and 64 KB of text; more is refused,
    and so is an input that is none, by the field.
  - A watch that is none of the tab's is refused: "The watch 7 is none
    of tab 100001's."
  - A dialog the page opens stops it: the acts left in the batch are
    not done, and none is while it shows.
- **The layout follows who acted last** (decision 6): an input from a
  watch the page is not laid out for lays it out for that watch first,
  and that watch is then the last of those that came, so when it goes
  the page is for the latest of the rest, as part 2a has it. Opening a
  watch still lays the page out for it.
- **`typing {on}`** on the watch: whether the page's focus is where one
  types, an input of a text kind, a textarea, or text one may edit,
  through shadow trees and the page's own frames. The driver reads it
  from the page after an input that may move the focus (a pointer up, a
  touch's end, a key, text), as a new document loads, and as a watch
  begins, and tells every watcher when it changed. A new watcher hears
  it with `page` and `state`, when it is on.
- **`copied {text}`** on the watch that pressed the keys, and no other:
  the text selected in the page, or in the field its focus is in, read
  as C or X goes down with Ctrl or Meta, before the key is done, as a
  cut takes it away. 1 MB at most; nothing when nothing is selected,
  and never a password field's.
- **The waits are the engine's, with the tab** (decision 5;
  `machine.rs`): the Agent whose call came to it last, the Agent the
  Person stopped, and the Agent that handed it over with its why. They
  go with the tab, and with the driver.
  - `browser.stop {tab}` stops the Agent whose call came last, until
    `browser.let_drive {tab}`. With none to stop, nothing changes.
    Every call of that Agent on that tab is refused then, in the
    window's words: "The Person stopped you on tab 100001. Do not use
    it until they let you drive again: say where you stopped and end
    your turn, and they will tell you." Other Agents are not stopped,
    nor that one on another tab.
  - `browser_handoff` on a machine's tab is refused no more: the tab
    waits as handed over, and the answer is the window's. Every
    Agent's call there is refused until `browser.hand_back {tab}`: to
    the one that handed it, "You handed tab 100001 to the Person: "Sign
    in to GitHub". Do not use it until they hand it back: end your
    turn, and their message says when."; to another, "Tab 100001 is the
    Person's now, for a step of theirs. Do not use it until they hand
    it back." `hand_back` answers `{agent, why}` of the handoff it
    ended, for the Pane to tell that Agent in its Task, as the window's
    does; a tab not handed over is refused, "Tab 100001 is not handed
    over."
  - The three need `Decide`, so the kernel refuses an Agent: "Only a
    Person decides what an Agent asked."
  - A wait refuses before the site's rule is asked, and before the
    driver hears.
- **`state` says the waits**: `stopped`, the stopped Agent's id;
  `handed {agent, why}`; and `question {thread, ask}` beside `asks`,
  the Question in the Task that asks for the site, which a Pane answers
  through `agents.answer` with `once`, `always` or `deny`: one road,
  and the card in the Task closes itself. A change of any is told at
  once, as `asks` is. No state is said before the driver said who
  drives.
- **An Agent hears once that the Person acted** (ADR 0029, decision
  5): each Agent that called on the tab has `touched` true in its next
  answer that says where the tab is, and a snapshot is new. A pointer
  that only moves touches nothing; a down, a wheel, a key, text, a
  touch and the Person's own `browser.navigate` do. The engine keeps
  it, which hears each of the Person's acts; the driver's answer says
  false.
- **`browser.close {tab}`**, the tool `browser_close` (question 10),
  closes a machine's tab for everyone, and its watches end `closed`. It
  answers "Closed tab 100001." An Agent closes its Project's, where the
  tools are on and no wait holds it; another Project's is a tab there
  is not. A window's tab is refused: "Tab 7 is in the window: your
  Person closes it there." The four calls above say of one, "Tab 7 is
  in the window: your Person acts in it there."
- **`browser.open {url, machine}`**: `machine: true` opens the tab on
  the machine even while a window is open there. Only the Person's is
  heard; an Agent's tab opens where it did, the window is told of no
  flag, and the tool's schema has none. A Person's tab shows no
  Agent's step.
- **A file chooser a page opens is cancelled**, and the page hears its
  `cancel`: `Page.setInterceptFileChooserDialog` with `cancel`, on the
  tab's session. Playwright's `filechooser` could only set no files,
  which the page hears as a change.
- **Tried:** the driver's tests on Chrome for Testing 156 on devbox,
  sandbox on: a click by the pointer, trusted and by the left button;
  keys typing into a field, with Shift, Backspace and a Cyrillic
  letter; text put in at the caret; the wheel; a finger's tap on a
  phone's page, and in a field; `typing` on and off, to each watcher
  and to one that comes; Ctrl+A, Ctrl+C and Ctrl+X in a field and
  Meta+C on a triple click's selection, each to the watch that pressed
  it alone; the layout following who acted, and the last of the rest
  once that one went; a click landing while an Agent's `wait_for` held
  the tab's turn; a dialog stopping a batch; the bounds and the
  refusals; a file chooser; the tab closing for three watchers. The
  engine's tests with their own driver: each refusal above in its
  words, for an Agent, another Project and a window's tab; stop and
  let drive, handoff and hand back, with their `state` events; the
  Question's thread and ask; `touched`, once; `machine` beside an open
  window; `browser_close`; `typing` and `copied` handed on. By hand,
  the engine part with the real driver and Chromium (the test
  `live_…`): the Person's click, the Agent's answer saying so, and
  `browser_close`. **Not tried:** a Pane, so no real pointer, keyboard
  or phone; a real link between two machines; a real Harness; macOS
  and Windows, and so Meta's editing keys on a Mac's Chromium.
- **Not yet:**
  - The Pane: part b.
  - Issues, each: a page's own copy button, which presses no keys;
    pasting pictures and files, and choosing a file; a draft of an
    input method, before its text; the pointer's shape; sound.
  - `browser.tabs` says `driven` false of a machine's tab: slice 4.
  - A call of the stopped Agent that runs as the Person stops it ends
    by itself: the window's ends at once.
  - A page dialog on a machine's tab is answered by an Agent's
    `browser_act` alone: the Person's acts do not reach a page that
    shows one.
  - One Agent is stopped in a tab at a time: stopping the next one that
    drives it lets the first drive again.
  - A focus that an Agent's act or the page's own script moved is told
    at the Person's next act, not at once.
  - On a Mac's Chromium, Meta with A, C, X, V or Z may edit nothing:
    the driver names no editing command with the key, as Playwright
    does there. Untried.

### The Person acts from the Pane (slice 3, part b)

_The browser Pane sends what the Person does over a machine's picture,
and draws what waits for them there, on the desktop window and on the
web client. Roma's picks of 2026-12-02 on the mock, all A, are named by
their numbers there._

- **The acts go under the Pane's watch** (`apps/browser/pane/src/acting.ts`,
  `use-watch.ts`): the pointer's moves, presses and lifts, with the
  right and the middle button and which click in a row it is; the
  wheel; and a phone's fingers, each touch with those still on the page
  after it. A place in the Pane is a place in the page through the
  fitted picture, and none in the bars beside it; a drag that left the
  picture ends at the page's nearest place. One `browser.input` flies
  at a time. What happens meanwhile waits and goes as the next call:
  the moves between two other acts as the last of them, the wheel's
  turns summed, a press and a lift never dropped, the order kept, 200
  acts and 16 thousand characters a call at most. A call that fails
  loses its acts alone. A watch that began for a new size has no id
  until its first frame, and what was typed meanwhile waits for it, 2 s
  at most.
- **A click gives the picture the focus**, in a field nobody sees, over
  the picture. A key goes to the page as it is pressed, and its lift
  after it, as the focus leaves too. One the window takes never comes
  there: the window's router hears a key before any Pane does
  (`client/web/src/window/keys.ts`), so Banda's keys and the browser's
  work over the picture as main makes them work over a page of the
  window's. On an Apple device ⌘ with A, C, X, V or Z goes as Ctrl, with
  its lift at once, as macOS says none.
- **The clipboard is the device's**: Ctrl or ⌘ with V, and Shift with
  Insert, send no key, and the device's own paste gives its text, which
  goes as `text`, a long one in pieces; `copied` writes the device's
  clipboard, by the helper every Pane copies with.
- **What an input method composes goes as text once composed**, not its
  draft (`keyboard.ts`). A phone's keyboard names no key and composes
  every word, so there the page has each letter as the field takes it:
  what changed in the field goes as Backspaces and text, a line's end
  as Enter. The field is never empty, as a phone's keyboard says no
  Backspace in an empty one.
- **Pick 4, the pills are the window's own**, the same components over
  the picture as over a page of the window's: the Agent's with
  **Stop** (`browser.stop`), and its mark on the tab a Stop under the
  pointer; "Stopped … Let drive again" (`browser.let_drive`); "Let …
  use github.com? Once, Always, Deny", which answers the Question in
  the Task through `agents.answer`, so the Task's card closes itself
  and the engine tells the Agent; and the handoff's card, whose "Done —
  hand back" ends it (`browser.hand_back`) and tells that Agent in its
  Task, "Done: Sign in to GitHub. Carry on.", as the window's does. A
  machine of before part a names no Question: its pill keeps "Answer in
  the Task". The Agent's pill and glow show only while its turn runs,
  as in part 2b, and not in a tab it handed over or was stopped in. The
  line "You can watch this tab…" is gone.
- **The row is live**: Back, Forward, Reload, their keys, and the
  address, which is edited as a tab of the device's is, go through
  `browser.navigate`. What the machine refuses, as a tab with nowhere
  to go back, is said in a toast, in its words.
- **Pick 2, the close button, A**: it closes the tab on its machine,
  for everyone, "Close tab on arc", and so do Ctrl+W and the middle
  button. Closing the Pane only stops watching. While an Agent drives
  the tab its mark stands where the button was, and Ctrl+W does
  nothing: nobody closes a tab under an Agent's hands by a slip. A tab
  its machine has no more is still taken out by "Close tab".
- **Pick 1, "Open on arc", A, and where it differs**: `browser.open
  {machine: true}` opens a blank tab on the Project's machine, the Pane
  watches it, and the address has the focus. The mock drew the chevron
  beside "+" in a Pane of arc's Project that held a tab of the Mac's
  too. Part 2b has no such Pane: one of another machine's Project
  holds no tab of the device's (decision 1). So there, as on the web
  client and a phone, "+" and Ctrl+T open on the machine, "New tab on
  arc". The chevron, with "New tab" and "New tab on devbox", stands
  where a Pane holds both: one of this machine's Project that watches
  a tab of the machine already.
- **Pick 3, a phone's keyboard, A**: it comes up while `typing` is on,
  as the field takes the focus, and goes as it is off. The handoff's
  card is away meanwhile. The Pane keeps above the keyboard, by the
  window's `visualViewport`, and its new size opens a new watch, which
  lays the page out for what is left; a watch says `typing` again
  before its first frame, so the keyboard stays between the two.
- **A phone's count opens a sheet**: Back, Forward, Reload; the
  Project's tabs on the machine, each shown by a tap and closed there
  by its button; "New tab on arc". It always shows there, with one tab
  too.
- **Watch stands on a handoff's line too** (`WatchCall.tsx`): the
  answer "Handed tab 100001 to your Person.", so on a phone the Person
  gets from the Task to the tab.
- **Pick 5, the layout** is the engine's; nothing in the Pane.
- **Tried:** the unit tests of the queue, the place in the page with
  bars, the click count, ⌘ as Ctrl, the fingers after a touch, the
  text's pieces, and what a phone's keyboard wrote; of the watch's
  waits, its id and `typing` across a new size. `browser-watch.spec.ts`
  on Chrome for Testing 156 on devbox, the Mac's window and arc: a
  click in the picture and keys reaching the page, the address and
  Back, Stop and Let drive again with the Agent's refusal between, the
  site's answer on the pill closing the Task's card, the handoff's card
  and the Task hearing Done, a new tab on arc and its close button. By
  hand in a trial on devbox: all of that in a window at 1440, the
  chevron's menu, Banda's keys and the browser's with the focus in the
  picture, a link followed; and the web client as a phone, 390 wide,
  at the engine's door: a tap in a field giving the field the focus
  and a tap out taking it, text and a Backspace by the keyboard's
  road, the card away meanwhile, the sheet, another tab by its row.
  **Not tried:** a real phone, so no real keyboard, no Pane above it,
  no pinch, and no iOS, where a field may take the focus only in the
  Person's own gesture; an input method; a real paste and a real copy;
  an Apple device's ⌘; a real link between two machines; a real
  Harness; macOS and Windows.
- **Found, not fixed:** an address the machine could not open says
  Playwright's own words in the toast, with its call log, and the
  picture stays blank: the driver's refusal is not yet the Person's
  words.
- **Not yet:**
  - A Pane of another machine's Project with a tab of the device's
    beside it, as the mock drew it; and New Pane on arc offering a
    browser, which would open on arc.
  - Back and Forward are never dimmed for a machine's tab: the watch
    says nothing of its history.
  - The sheet is not swiped away, nor a row in it: its buttons close.
  - The input method's own window is at the picture's corner, not at
    the page's caret.
  - The pointer keeps the device's shape over the picture; Ctrl with
    the wheel may zoom the client's own page as well.
  - On a phone a tab that opens with a field in focus brings the
    keyboard up at once.

### The Project's machine tabs, said as they change (#2030, part a)

_A machine's tab is to show as one card on its Task's composer: the
Agent drives it, it is idle, handed over, stopped, or asks for a site.
The Pane needs the Project's machine tabs with that, live, and without
watching each. Until now only a watch's `state` said it, and nothing
said a tab closed. This is the engine's and the driver's side; the card
is part b. Roma's picks of 2026-12-02 on the mock `tab-card.html`: all
A._

- **A tab in a list says more, to the Person** (`SeenTab`,
  `apps/browser/engine/src/lib.rs`): `driving`, the Agent whose call
  came to it last and its step, as a watch's `state.driver` without
  `at`, which would change the list with every move of the cursor;
  `asks` and `question`, the site that Agent may not use yet and the
  Question that asks for it; `stopped` and `handed`. Each is left out
  when there is none, and only a machine's tab has them. `browser.tabs`
  by the Person answers them too. An Agent's list is as it was.
- **`browser.following` is a stream of the list**
  (`apps/browser/engine/src/following.rs`): the Project's machine tabs,
  whole, first at once and then each time the list differs from the
  one said last. Only the Person follows, with the right a watch
  needs. It starts no driver: while none runs the list is empty, and
  it says the tabs once one does. It ends when its listener goes. It
  takes no picture and lays no page out, so following costs the page
  nothing.
- **What makes the engine read the list again** is a count the tabs
  keep (`Tabs::lists`, `machine.rs`): a tab kept or let go, an Agent's
  call that came to a tab after another's, a wait that began or ended,
  the driver starting or ending; and a site's Question that began or
  ended (`Asks::changes`). Changes that come while it reads make one
  more read, not one each.
- **The driver says its tabs changed in a line of its own**
  (`apps/browser/driver/src/browsers.ts`, `lines.ts`):
  `{"changed": "tabs"}`, with no id and no watch, and nothing of what
  changed. It says so when a tab opens or closes, when an Agent takes
  a tab or its step changes, and when a page's main frame goes to
  another address or loads; the title is read with the list. At most
  once in 100 ms: what changes sooner is said with the next line. Its
  `tabs` answer names each tab's `driver`, the Agent and its step.
- **Additive:** an older Pane ignores the new fields and never asks
  for the stream; a machine with an older engine refuses the stream as
  a method it has not, and its Pane shows the tabs as before.
- **Tried:** the engine's tests with their own driver
  (`tests/machine/mod.rs`): the first list, and that following starts
  no driver; a tab an Agent opens, with `driving`; its next step and
  address; Stop and Let drive again; a handoff and its hand back; a
  site's Question and its answer; a closed tab; a driver that ends and
  the next one's tabs; nothing said twice the same; another Project's
  list empty meanwhile; an Agent's `browser.tabs` with none of the new
  fields, and an Agent refused the stream. The driver on Chrome for
  Testing 156 on devbox (`chromium.test.ts`): the line on open, a
  step, an address and a close, none for the same step again or the
  Person's own call, and never two within 100 ms. **Not tried:** a
  Pane, which part b brings; a real Harness; a real link between two
  machines; macOS and Windows.
- **Not yet:**
  - A title a page changes by itself after it loaded is said with the
    next change, not at once.
  - A list the driver does not give in time leaves the last one
    standing until the next change.

### A machine's tab is one card on its Task's composer (#2030, part b)

_The Pane's side of #2030: the card, drawn from the list part a says.
Roma's picks of 2026-12-02 on the mock `tab-card.html`, all A, are
named by their numbers there. Track 1, story 1, SE9._

- **Threads has a Slot on its composer**, `thread.docked`
  (`client/ui/src/slots.ts`, `apps/agents/pane/src/thread/Docked.tsx`):
  what an App docks there is drawn above the Question's place, always
  in sight, and is given the Thread and `claim`. The browser fills it
  (`apps/browser/pane/src/TabCards.tsx`; its model, `tab-cards.ts`).
  The Slot on a tool call's line, `thread.call`, is gone, with
  `WatchCall.tsx` and `ToolCall`'s `after`.
- **Pick 1, the card is docked on the composer**, one for each of the
  Task's tabs. A tab is a Task's while its Agent's call came to it
  last, was stopped in it, or handed it over (`driving.agent`,
  `stopped`, `handed.agent`): one the Person opened themselves, or that
  another Task drives now, is not. The Agent is found from the Thread
  through the window's lists, as its turn is.
- **Each card** has the page's title, or its address while it has
  none; the machine's mark and name, the site, and how the tab stands:
  - the Agent drives, while its turn runs: its step, **Stop**
    (`browser.stop`) and **Watch**;
  - no turn runs: **Watch** alone;
  - handed over: an orange ring, "Your turn", the Agent's reason as
    the title, **Open tab** and **Done — hand back**
    (`browser.hand_back`, then the message to the Agent, by the Pane's
    own `handBackThere`);
  - stopped: "Stopped", **Let drive again** (`browser.let_drive`) and
    **Watch**;
  - asks for a site: "Asks you · Let this Task use github.com on arc?",
    how long each answer holds, and **Deny**, **Always**, **Once**,
    through `agents.answer` as the Pane's pill answers.
- **Pick 2, the site's Question is the card.** While it shows, the
  card claims the Question (`claim`), and the Thread draws no drawer
  for it, nor takes its keys (`claims.ts`). Only an App's own Question
  can be claimed. Its line in the Task stays.
- **Pick 3, Watch is on the card alone.** A press on the card or on
  Watch shows the tab beside the Task by the rule a tab an Agent opens
  goes by (`placing.ts`). While a browser Pane shows the tab, the
  button says **Watching**, and a press opens nothing.
- **The tab opens beside the Task by itself**, on a desktop, as in
  slice 2: once in a window's run for each tab of the Task, while the
  Task is shown and its turn runs, and the Person's Pane keeps the
  focus. The card does it, not a call's line, so a folded group of
  calls or a Task scrolled away hides no tab (#1989).
- **Pick 6, two cards at most.** More fold into one line, "2 more tabs
  on arc", which opens them. A tab that waits for the Person, handed
  over, asking or stopped, always shows, first; the others show the
  tab opened last first.
- **The list is followed** (`machine-tabs.ts`): one `browser.following`
  a Project while a card or a browser Pane reads its machine tabs, and
  none otherwise; one Task shown in place of another keeps it. A
  machine that ends or refuses the stream, as an older build, is read
  with `browser.tabs` as before, and has no cards, as its list names
  no Agent.
- **Pick 4, on a phone leaving a tab never closes it.** The header's
  way back closes the Pane (`pane.close`), which stops watching; a tab
  closes only in the tabs' sheet. One Pane watches a Project's machine
  tabs there: Watch and Open tab show the tab in the browser that
  watches them already, brought to the front, and open a new one only
  when there is none.
- **Pick 5, Done — hand back in the Pane on a phone** hands the tab
  back and closes the Pane, so the Person is in the Task again.
- **Where it differs from the mock:** the way back is the chevron
  alone, not "‹ Task": the window's header does not know what a Pane
  goes back to (`client/web/src/phone/back.tsx`). A card has a globe
  for every page: a machine's list names no icon. The machine's list
  says the Agent whose call came last to each tab, not which tab it is
  in now, so each tab of a Task whose turn runs has Stop.
- **Tried:** the unit tests of which tabs are a Task's, each state's
  words and acts, the fold, the claim, and the followed list with its
  fallback; the card drawn in the Slot with a stream of the test's own
  (`client/web/src/tab-cards.test.tsx`): the acts' calls, the claim,
  the tab by itself and a phone's Watch. `browser-watch.spec.ts` on
  Chrome for Testing 156 on devbox, the Mac's window and arc: the card
  with no line of the Task naming the tab, Watch and Watching, Stop
  and Let drive again from the card, the site's answer and the hand
  back from it, more tabs folding; and a phone, 390 wide at arc's
  door: the card, Watch, the way back leaving the tab on arc, one Pane
  for two tabs, and Done — hand back going back to the Task. **Not
  tried:** a real phone; a real Harness; a real link between two
  machines; macOS and Windows.
- **Not yet:**
  - "‹ Task" beside the chevron on a phone.
  - A tab of the device's, which an Agent drives in the window, has no
    card: slice 4 brings it the same road.
  - A tab the Person stopped watching appears by itself once more
    after the window is reloaded while its Task's turn still runs.
  - The card's page has no icon of its own.

### An Agent's tab opens on the machine beside an open window (slice 4, step 1)

Roma's call on question 2 stands, after the screencast was seen in
slices 2 and 3: one road for every Agent tab. It is built in two steps,
so that the first can be tried and taken back.

- **Step 1, this one.** An Agent's `browser_open` opens a machine's tab
  whichever window is open, where the machine's browser is set up: its
  driver runs, or this Banda carries one with a Node to run it on and
  its Chromium is fetched and allowed (`Machine::set_up`, which starts
  nothing). The tab then lives on when the window closes or restarts
  for an update, any client watches it, and its Task's composer has its
  card.
- **Where it is not set up yet**, an Agent's tab opens in the window
  while one is open, as before, and on the machine with none, which
  fetches the browser or asks the Person to allow it. So a machine that
  never set its browser up changes nothing, and neither do the window's
  tests, whose machines have no Chromium.
- **The Person's own `browser.open`** is as it was: in the window while
  one is open, on the machine where they say so.
- **A tab the Person lent** stays the window's, and is asked there.
- **What the Person sees change** on a machine with a window and the
  browser set up: an Agent's tab is a machine's tab, marked with its
  machine and shown from its frames, not a page of the window. It has
  no DevTools and no extensions. The Agents' sign-ins of the window's
  own profile are not in the Project's profile on the machine: an Agent
  signs in there once more, by a handoff.
- **Tried:** the engine's tests with the fake driver: beside an open
  window an Agent's tab opens on the machine and the window is asked
  for none; a tab of the window's is asked there still; with no driver
  carried, the window opens it as before. **Not tried:** a real window
  with a real Harness.
- **Step 2** is below.

### The window holds no tab of an Agent's (slice 4, step 2)

- **One road.** `browser_open` opens a machine's tab, always: the
  fallback to the window is gone, and so is the Person's own
  `browser.open` in the window and its `machine` flag, which an older
  window may still send and nothing reads. A machine whose browser is
  not set up fetches it on the first call, or asks the Person to allow
  it in the Task, as with no window before.
- **What the window lost:** the Agents' profiles
  (`persist:agents-<project>`), which attach no page now; `Drive.open`
  and main's answer to `open`; whose a page is (`Tabs.whose`,
  `profiled`), as every page is the Person's; the blocker's request
  filter in the Agents' profiles; the refusal of a client certificate
  and of `file:` there; `agents` in a tab's args, in `open` and
  `create` of `BrowserNews`.
- **What it keeps:** the Person's tabs, the extensions, and lends. An
  Agent reaches a tab of the window's only while the Person lends it
  its Thread, and Banda's hands there are as before: the tab's own
  socket, the site's question, Stop, the handoff. A tab a lent tab's
  page opens is the Person's, and is not said to the Agent.
- **A Pane kept by a Banda before this** may hold a tab that names its
  Project as `agents`, or an address alone: `readArgs` leaves both
  out, so no page an Agent chose loads in the Person's profile.
- **`open_pane` opens an Agent no browser.** It is refused with the
  way: `browser_open`, whose tab shows beside its Task. Of a browser
  Pane, `panes` shows an Agent which machine's tabs it shows, by their
  ids, and nothing of the Person's.
- **What the Person sees change**, on every machine with a window: an
  Agent's tab is always a machine's tab. On a Mac or on Windows the
  machine's browser is fetched the first time an Agent opens a page.
  A machine's tab has no blocker, no extensions and no DevTools.
- **The window's tests** of an Agent's drive run on a tab the Person
  lent (`lentTab` in `browser.spec.ts`): they need no Chromium on the
  runner. What only an opened tab did is the machine's to test
  (`browser-watch.spec.ts`, where `BANDA_CHROMIUM` names one).
- **Tried:** the engine's tests with the fake driver; the window's
  unit tests; `browser.spec.ts` on devbox. **Not tried:** a real window
  with a real Harness; the machine's browser on macOS and on Windows,
  where it is now the only one an Agent has.
- **Not yet:** the Agents' old profiles stay on the disk, under the
  window's `Partitions/`; the window keeps its own Playwright for lent
  tabs beside the driver's.

### A Visual's page is laid out on the machine (slice 5, step 1)

- **Where.** `preview_visual` and the heights `show_visual` asks for go
  to the machine's browser where it is set up: its driver runs, or this
  Banda carries one with a Node and its Chromium is fetched and allowed.
  The driver answers `heights` and `lay_out` as the window's main does
  (`apps/browser/driver/src/laying.ts`). So an Agent checks its Visual
  with every window closed, and on a machine with no screen.
- **Where it is not set up**, the engine asks the window on this
  machine, as before. A page's layout never fetches the browser and
  never asks the Person for it: only `browser_open` does. That is this
  step; the window's handlers go in step 2, once the machine's browser
  was tried on macOS and Windows.
- **A Chromium with no profile**, beside the Projects' own: started on
  the first page, closed a minute after the last. Each page has a
  context of its own that keeps nothing, with no permissions and no
  downloads; a page it opens is closed, and a navigation away is
  answered with no content, so the page stays. The page is served at an
  address of no site, dressed and sandboxed by its response as the
  window serves it.
- **The look** is this machine's, as `banda look` says it there, read at
  each ask: the engine gives it with the request, and the driver makes
  the page's variables of it as the window does. A page checked on arc
  wears arc's theme, not that of the device that watches the Task.
- **One page for all.** What a Visual's page is dressed in, the look it
  wears, how its height is read and what the check keeps of its console
  and its picture moved to `sdk/contract/src/visual.ts`, which the
  window's main, the Thread's frame and the driver all take.
- **The agents' part does not know the browser's.** The engine hands it
  what asks (`laying::LaysOut`), as it builds the browser's part.
- **Tried:** the driver on Chrome for Testing 156 on devbox: heights at
  two widths, the picture's size, a page taller than the check
  pictures, a page that tries to leave; the engine's part with the fake
  driver; and end to end, an Agent on a machine with no window checks
  and shows a Visual; a page's picture in the look's dark and
  light, by eye. **Not tried:** macOS and Windows.

### No window lays a Visual's page out (slice 5, step 2)

_Roma's call on 2026-12-03, before the machine's browser was tried on
macOS and Windows: build it, and try both steps at once._

- **One road.** `preview_visual` and `show_visual`'s heights ask the
  machine's browser alone. The window's main no longer answers `lay_out`
  and `heights` (`apps/agents/desktop/src/preview.ts` is gone), so a
  check is the same with a window open, closed, or on another device.
- **A check starts the browser**, as a tab does: the driver, and the
  fetch of its Chromium where it is not here, with the words that say
  how far it is. It has no part in a Task, so where the system wants
  the Person's leave first it asks nothing and says the way that does:
  "Banda's browser for Agents is not set up on this machine, and it
  lays a Visual's page out. Open any page with browser_open: Banda then
  asks your Person to set it up. Or show the Visual unchecked."
- **The heights stay a hint.** Where the browser is not set up, a show
  starts nothing and fetches nothing: the frame takes the Agent's
  height, and fits its page once that loaded.
- **CI runs the machine's browser.** The window's parts fetch the
  pinned Chromium (`ci/chromium.sh`) and name it in `BANDA_CHROMIUM`, so
  the specs of the machine's tabs and of a Visual's check, skipped
  there until now, run on every PR.
- **Two faults of step 1, which the window's answer hid.** The driver
  took eight widths at most and the engine asks nine, so a show's
  heights were refused and the frame took the Agent's height; and a
  check's console left out what a script threw and nothing caught. The
  window's specs of the show and the check, now on the machine's
  browser, found both.
- **Tried:** the engine's tests of each refusal; the window's specs of
  the check and the show on devbox, with Chrome for Testing 156. **Not
  tried:** macOS and Windows, where a check now needs the machine's
  browser to start.

### A check says the colours it wore (2026-12-03)

_From Roma's try of slices 4 and 5 on arc and the Mac, where the
machine's browser ran at first go: the Chromium fetched itself on
macOS, and a tab, a check and a show all answered._

- A theme with one scheme shows that one whatever is asked (ADR 0100),
  so on both machines `appearance: "light"` and `"dark"` gave the same
  picture, and the answer said nothing of it. `preview_visual` now
  answers `appearance`, the scheme the page was laid out in, and its
  words to the Agent say why it may differ from what was asked.
- **Tried:** the window's spec of the check, in both, on devbox, whose
  look has both schemes. **Not tried:** Windows.

