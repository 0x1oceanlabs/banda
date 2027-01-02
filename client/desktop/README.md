# The desktop

`client/desktop`: Electron's main process. It starts or finds the engine,
serves the page and hands it the engine's address. How its code is
written is in [`AGENTS.md`](../../AGENTS.md#effect-in-the-windows-main-process).
[The architecture](../../docs/architecture.md#window) is the map this
page is one part of. A change to main changes this page in the same PR.

## What it does

- **The Mac's system glass** stays installed when the main window hides
  or minimises. Until the first frame back, and as the window maximises
  or changes full screen, the look's background covers the desktop while
  macOS restores the blur (`os-window/material.ts`, ADR 0030).

- **The page reaches the engine only through the API.** Electron main gives
  it one thing: the engine's address, through `window.banda.engine()` in
  a sandboxed preload. That address is the engine's door (ADR 0124,
  decision 5): main pairs the window with its own machine each time the
  engine starts, by this device's key, kept in `device.key` in Banda's
  state for its owner alone (`client/desktop/src/key.ts`), and hands the
  page the door, the device and the host key. Once the page's session
  there ends as revoked, as after the machine joined a network that knows
  this window by another id (ADR 0164), main hands it that id
  (`hostPair("")`, once); a window removed, there or on another machine,
  is paired again so at once, by a new id that counts there alone: its
  own machine never shuts it out (ADR 0164, decisions 5 and 7). It signs the page's `hello`
  to that door (`window.banda.sign`), and the `ask` this window makes at
  a door it is added by (`hostAsk`, ADR 0152: from Banda's own origin, as
  a desktop, by this device's key), and nothing else, so the page holds
  no key and never the owner secret (P1-12, #3566). While it is not
  paired, main tries again, and after one try (10 s at most) the page
  shows this machine away in its words, with what to do. Each try here
  and request to pair again there goes in `window.log`, with the machine,
  the device ID when known and the code and words of a refusal (#3037).
  Main tells the
  page this machine's own engine first of the hosts (`hosts.current`,
  `hosts.listen`), as the host with no name (#3583): connecting, live,
  stopped, or refused in those words and why (`notLetIn`: older, taken,
  silent or other, with the engine's own words), which the page draws
  as a card while it starts (#3591). For an older engine the card quits
  Banda and opens it again (`quit(true)`): main asks first while Agents
  work, in Quit's words, since the page cannot count them yet. The page's own engine reads them
  from it, not from an error's, and asks again as it is let in or told
  a new why.
  No page gets the secret.
  For another machine held by its host key alone, the engine tells
  main which device its door welcomed (`Held.device`). A join can
  change the device ID in the list. Main keeps the same hold through
  that change so the page's calls on the relay can finish (#3358).
  When an older engine omits the ID, each live address takes it from
  the latest hand for the same host key.
  Connect checks where it asked first (`invitations.ts`). A direct
  address answers for one machine, a relay for many. Each answer
  can be used once. Connect refuses a machine already in the list
  before spending its invitation. After the engine reports that this
  machine revoked the device, a fresh link for the same host key can
  pair it again in the same row (#5056). So can its bare address, once
  that machine's Person allows the code (#4669). Main keeps the name, other
  road and ssh login. It hands the new device ID to the engine and
  asks it to retry. An older engine can report a live connection
  before the new list arrives. For that same machine, main then uses
  the ID the engine just accepted.
  The page served for development (`pnpm --filter @banda/desktop dev`,
  Vite's own origin, in a window that is not packaged) pairs by a key of
  its own (`dev-page.key`) as a device of that origin, "Development page
  on <machine>" in Settings → Devices (#3577). Not this machine's own
  window, it starts with workspaces of its own and keeps them; main
  reaches no other machine for it.
  The page is served from `app://banda`, out of the app's own folder; a
  view of its build that is there no more, as the app was replaced under
  its window, out of the copies of Banda in place (`fileFor` in
  `src/os-window/page.ts`, #1721). It has a
  strict Content Security Policy. It cannot navigate, open windows or get
  permissions, and links open in the browser. It may run WebAssembly
  shipped with it, which Ghostty draws terminals with.
- **The window reaches the engine; it does not own it** (ADR 0086,
  decisions 1 and 3). Main runs `banda start --with-parent`, which starts
  the engine when it does not run, prints where it listens, and follows
  it while the window is open; where the engine is the window's child,
  it is the engine, `serve --with-parent`, and its stdin closing stops
  it. When Quit Banda stops the engine, here or by `banda stop`, the
  program ends with code 0 and the window quits. Stopped as asked by
  anything else, as its unit stopped by hand, it ends with code 3: the
  window stays, its Panes say Banda is stopped on this machine, and
  Start starts it again (ADR 0124, decision 9). When it crashed, main
  starts it again (waiting up to 10 s between tries). Closing the
  window does not stop the engine: where Banda lives in the menu bar or
  the tray the window hides, and where it closes, the last one quits the
  app and an engine that is the session's service goes on, with its
  Agents (the cases are the next but one point's). Quit Banda
  (`banda.quit`, Ctrl+Q, but for a terminal's program, whose key it is
  there) asks first while Agents work, then main runs `banda stop
  --force`. Quit asks in one set of words everywhere, the page, macOS's
  dialog, the menu bar and `banda stop` alike: "2 Agents work on this
  Mac" (this computer, off macOS) / "Quitting Banda stops them too." /
  "Quit anyway" or "Cancel", Cancel the default; with one Agent, "An
  Agent works on this Mac" / "Quitting Banda stops it too."
  (`engine/src/quit.rs` writes them for the contract's `quitAsks`). On
  macOS the app stays, and its engine, a launchd job, outlives it
  (`client/desktop/src/closing.ts`): closing the main window hides it,
  once its page has drawn the frame it is at, or 250 ms on (#3983), its
  page left to call the Person and sound, and its Panes' own windows
  close; the menu bar's Open Banda or a row of its menu, or Banda opened
  again, shows it. In the page ⌘Q is Quit Banda's own key. The menu
  bar's Quit Banda, the app menu's and the Dock's Quit, and ⌘Q where the
  page leaves the key (in a terminal, over a dialog, with the window
  hidden), run `banda stop`, which stops the engine where no Agent
  works; where some do, the page's Quit Banda asks first while its
  window shows, or a system dialog does when no window shows, the page
  crashed or loads, or the Person quits again within 10 s. A logout,
  restart or shutdown quits without asking. In main, whether Banda quits
  and Quit Banda itself are one service, `os-window/quitting.ts`, which
  the windows close or hide by and the bridge's `quit` is answered from;
  what the app is asked from outside its windows (to quit, for its
  window by the Dock's icon, its last window closed) is answered in
  `os-window/asked.ts`, over the windows; the rules both follow are
  `closing.ts`'s.
- **On macOS Banda lives in the menu bar** (ADR 0086, decision 4; the
  accepted mock, mac-menubar-v1). With no window open, Banda.app keeps
  running with no Dock icon, only its icon in the menu bar: the Dock's
  icon is there only while a window is open, shown or minimized, and
  stays as it is while Banda is hidden (⌘H); what it was last set to is
  kept in `os-window/dock.ts`. The icon is Banda's mark, a
  template in the menu bar's own colour: its hat a square at rest, a
  circle while Agents work, a triangle lit in orange while one asks the
  Person or failed, happy eyes while what waits is done, asleep and dimmed
  while the engine does not answer; beside it one number, how many wait
  for the Person, else how many work. Its menu, a plain macOS menu built
  again as its items change, never while it is open, lists this Mac's
  Threads, what waits first, then
  what works, then what waits on a fact (ADR 0168), each row opening its Thread in the window (the page's
  `pane.pick`); then Open Banda, the version, and Quit Banda (⌘Q while
  it is open). All of it comes from one child of main, `banda status
  --follow --with-parent`, started again when it dies (`status.ts`,
  `menubar.ts`, `tray.ts`; its icons drawn by
  `client/desktop/icons/menu-bar/draw.mjs`, which draws the five signs
  for Linux and Windows too, in `tray/`: each for a light bar and a dark
  one, a PNG at 1x and `@2x` and an `.ico` of 16, 20, 24 and 32 px;
  Banda Dev's and a checkout's mark has its lower tile in the channel's
  colour, drawn into a folder of its own, `banda-dev/` and
  `banda-local/`, where every sign is a picture for a light bar and a
  dark one, on macOS too, as a mark with a colour is no template (ADR
  0141, decision 5);
  whether a tray host is there to show one, `os-window/tray-host.ts`
  answers, as the window closes: on Linux the session bus's
  `org.kde.StatusNotifierWatcher`, asked with `busctl`, and anything but
  a clear yes is no; issue #1870). An engine with no app opens
  Banda.app hidden, by its path (`open -g -j <app> --args --hidden`),
  which then shows no window and no Dock icon, only the menu bar's; it
  never opens an app that runs, nor one the Person quit or ended with
  Force Quit, which leaves no crash dump newer than the app's lock and
  than the engine's last look that saw it run (a page's or the GPU's
  dump from before is not the app's), and
  stops trying after three opens with no app that ran five minutes
  (`engine/src/service/app.rs`).
- **On Linux and Windows the same icon and menu are in the tray** (ADR
  0136; the mock tray-linux-windows): a
  StatusNotifierItem on Linux, which a tray host draws (Waybar's `tray`,
  KDE, GNOME with the AppIndicator extension; with none, nothing shows
  and nothing says so), and Windows' notification area. From the same
  follower, by the same two files, with what those systems do not draw
  left out (`hasMenuBar`, and the platform `menubar.ts`'s functions
  take):
  - **The sign alone,** with no number beside it: only macOS writes one.
    The number is in the tooltip ("Banda Dev: 2 your turn") and in the
    menu's headings, which are lines that cannot be picked ("Your
    turn · 2", "Working · 1", "Waits on · 1").
  - **A Thread's row is one line,** "title · state", with no Project. A
    row that waits has its mark in colour; one that works has none, as
    nothing there colours a mark as the menu is, and neither has one
    that waits on a fact, whose row says on what: "Waits on #595" (ADR
    0168).
  - **The ink** is a picture's, not a template's: `tray/<sign>-dark` on
    a dark bar, `-light` on a light one, the asking hat in orange in
    both. Windows' taskbar says its own mode, apart from its apps'
    (`nativeTheme.shouldUseDarkColorsForSystemIntegratedUI`). Linux has
    no word for a bar's colour: the ink follows `nativeTheme`, which is
    the desktop's colour scheme while the look's mode is `system`, and
    the look's own mode otherwise (`os-window/material.ts` sets it).
  - **A click opens the window,** as Open Banda does. On Windows that is
    the left click, and the right one opens the menu. On Linux the host
    decides: Electron hears only an "activation" (the item's `Activate`
    and `SecondaryActivate`), whichever gesture the host takes for one,
    and the host asks for the menu and draws it itself, on a click of
    its own choosing.
  - **No icon on a Linux window with no screen**
    (`--ozone-platform=headless`: a hidden trial's, a test's), nor its
    follower: with no tray host on the bus Electron falls back to GTK's
    icon, and GTK ends the app where it has no display.
  - **Closing the window hides it where a tray host is known**
    (decision 2), as on macOS: the app stays in the tray, its page left
    to call the Person and sound, and its Panes' own windows close. The
    rules are `closing.ts`'s, which has the table of cases; the window
    follows them in `os-window/windows.ts`:

    | The main window closes | It | Then |
    |---|---|---|
    | macOS | hides | Banda lives in the menu bar |
    | Windows | hides | Banda lives in the notification area |
    | Linux, a tray host there | hides | Banda lives in the tray |
    | Linux, no tray host known, or a window with no screen | closes | the app quits; the engine, the session's service, goes on |
    | anywhere, as Banda quits or an update restarts it | closes | the app quits |

    On Linux the close waits for the bus's answer, some 10 ms (at most
    a second, then it is a no), since a host comes and goes: a window
    hidden with no icon could not be found again. A host that goes
    while the window is hidden leaves it so; `banda menu` or Banda
    opened again shows it.
  - **As Banda quits, it waits for main's parts to close,** 15 seconds at
    most, 60 on Windows (`closeParts`, `closing.ts`), and goes though one
    failed: a main left with no window would keep Banda from opening
    again.
  - **What shows a hidden window:** the icon's Open Banda or a click on
    it, a row of its menu, `banda menu`, a click on a notice, and Banda
    opened again. They are one function, the windows' `inFront`.
  - **A hidden window's page is `hidden`** (`visibilitychange`), as on
    macOS: the window is hidden, not minimized or moved away. The
    machine reads "the Person looks at this device" there, and pushes a
    call to the phone only when they look at none (ADR 0124, decision
    10); `e2e/tray.spec.ts` holds it.
  - **The icon's Quit Banda is Quit Banda:** it asks first while Agents
    work, in the page when the window shows and in the system's dialog
    when it is hidden, then stops the engine and quits, as macOS's Quit
    does (`quitting.byIcon`, then the same road). Any other quit the app
    is asked for there, as a signal a session ending sends, quits at
    once and stops no engine, as before; Ctrl+Q stays the page's key.
  - **Windows says once that Banda still runs** (decision 6), the first
    time its window hides: Windows 11 puts a new icon in the
    notification area's overflow. A system notification, silent, whose
    click shows the window: "Banda is still running" / "Its icon is in
    the notification area, under the arrow if you do not see it. Your
    Agents work on. Quit Banda is in the icon's menu." That it was said
    is the file `still-runs-said` in the window's folder of Banda's
    state (`os-window/still-runs.ts`).
  - **For the tests the tray is a recorded one** (`BANDA_TRAY=recorded`,
    as `BANDA_DESKTOP` is for the notices; a packed Banda ignores it):
    no `Tray` of Electron's, which a window with no screen cannot have,
    and `globalThis.bandaTray` in main to pick its menu's items and say
    whether a tray host is there.
- **The menus in main.** In main the icon, the app's menu (macOS's: the app
  menu, File, Edit, and Window, whose Banda shows the main window) and
  the door `banda menu [route]` knocks at (`door.ts`, ADR 0017) are one
  part, `os-window/menus.ts`, over the windows: the icon follows the
  status and the door is open while main's runtime lives, and the
  bridge's `menu` is answered there.
- **The window's look is its own machine's, which that machine's engine
  serves** (ADR 0146, decision 3; `look.ts`). Main asks the engine it
  runs beside, also while the window shows another machine's Tasks:
  `look.read`, and again each time `look.changed` says another `rev`, by
  main's one client of the engine. It runs no `banda look` of its own.
  What only the device knows it writes for the engine to read, in
  `device.json`, before it asks: the system's accent and contrast, on
  Hyprland the compositor's sockets, on Linux the desktop's names
  (`os-window/system.ts`). The window waits for its first look to open
  in its colours, 2 s at most: the look comes as the engine answers, so
  the wait is the engine's start, and only an engine that does not start
  or serves no look takes it whole. While the engine is away the last
  look stays; the client hears the stream again once it is back. An
  engine from before it served a look refuses the stream: main says so
  once, keeps what the window shows, and asks the next engine, the one
  an update starts. The engine and the look are Effect services in main
  (`Engine`, `Look`; ADR 0020), started by one runtime and stopped when
  it is disposed. The client then reconnects and follows on from the
  last event it delivered, so a Pane sees no gap.
- **Each Banda wears its own colour** (ADR 0033, decision 1; ADR 0141,
  decision 5). `src/channel.ts` names each channel's name, folder, app ID,
  icon and colour: Banda black, Banda Dev orange, a build from a checkout
  (Banda Local) yellow. The app's icons are drawn from it by
  `client/desktop/icons/draw.mjs`, an SVG and a PNG of 512 px each, and
  `electron-builder.config.mjs` packs the channel's as every system's.
  A window started from a checkout, not packed, has no icon of Banda's:
  the system gives it Electron's.
  On Omarchy Banda and Banda Dev each put a template of their icon,
  drawn by the same script into `icons/omarchy/`, in the Person's part of
  Omarchy's icon set (`~/.config/omarchy/icons/papercraft/`) as they
  start, and have Omarchy draw it in the theme's colours, as its own
  apps' icons, in the set in use (`entry.ts`). A file there that
  Banda did not write stays, as does a set cloned with git.
- **A packed Banda runs its own copy of `banda`** (ADR 0086, decision
  2), never the one inside its AppImage or its app, whose folder may go
  while the program runs. Main copies it into `<data>/engine/<version>/`,
  beside what its `--version` said, its line tables (`banda.dSYM` on
  macOS, `banda.pdb` on Windows), the ACP adapters the app carries, the
  driver of the Chromium its Agents browse in (`browser-driver/`, ADR
  0132), and on Windows the Node they run on there (`node/`), runs the copy once with
  `--version`, and renames it into place only when it says the same
  version and build id (`program.ts`). A copy in place is run again while
  it and what it carries are as long as the packed ones and it says the
  same, and one that goes while the window runs is made again before the
  next run. The last two versions are kept. On Windows, where nothing
  tells what runs, an old copy is renamed aside and removed there, its
  programs first; one Windows will not move, or whose program will not
  go, stays (ADR 0090, decision 5). A copy that cannot be made leaves the
  engine where it was packed, and a Problem says why. A `banda` that a
  package manager owns, as the AUR's, says so in `package-type` beside it
  and runs where it was put; a checkout's runs where cargo built it.
- **Banda and Banda Dev each put their own command among the Person's**
  on Linux (ADR 0141, decision 4): `~/.local/bin/banda` and
  `~/.local/bin/banda-dev`, written as the app starts where it keeps its
  own copies (`entry.ts`). It is a script that runs the newest copy, and
  refuses under another name, as a link to it has. Inside a Banda, where
  the engine names its program in `BANDA_BIN`, it runs that program
  instead: as `banda`, whichever Banda that is, and under its own name
  where that Banda is its own; `banda-dev` in a Pane of Banda stays Banda
  Dev. Banda knows the file
  it wrote by a line in it: any other file, link or folder there stays,
  and only `window.log` says so yet, not Settings. A checkout's Banda puts none, nor does one a
  package manager owns. The Mac's cask and Windows' installer do not put
  theirs yet.
- **What still runs from inside the AppImage** is Electron's, and, for an
  engine that is the window's child, the Node the ACP adapters run on,
  the window's Electron. An engine started as the session's service from
  an AppImage is not told that Electron, which goes as the AppImage
  stops. The adapters' files run from
  the engine's own copy, which carries them. A macOS app's copy also has
  `electron` beside it, which names the app's Electron, so an engine
  started with no window runs the adapters on it; an AppImage's copy
  names none, as its Electron goes when it stops, and such an engine
  looks for a `node` on PATH. On Quit nothing of it is left. When main is
  killed, `chrome_crashpad_handler` and the network service die with
  SIGBUS as the AppImage's folder goes; `banda` does not. That is
  Electron's helper, kept apart from the engine (seen on 2026-11-07).
- **Windows' installer shows Banda's card** (`setup/`, `banda-setup.exe`;
  ADR 0090): `installer.nsh` starts it and goes on silent, the card
  draws the install and asks NSIS's questions; how, in
  [the updates' page](../../platform/updates/README.md).
- **Only `window.banda` ties the page to the desktop.** It names no
  Electron API, so a browser can host it later; for now the engine lets in
  only `app://banda` and pages on localhost. Its channels are one table,
  `BRIDGE` in `client/desktop/src/bridge.ts`, each named by its path (ADR 0028):
  the preload builds `window.banda` from it, and in main each channel
  answers Banda's page alone, decodes its arguments with a `Schema` and
  runs one effect (`serve` in `@banda/desktop-kit`, ADR 0020). A module
  brings its part of the table and of main; `client/desktop/src/modules.ts`
  is the one file in main that names one.
- **A Pane has a window of its own when the main window pops it out**
  (ADR 0025, decision 9). It is the same page at `#pane/<id>`, drawing
  that Pane alone, in a solid window with the system's frame. Which Panes
  have one, opening and closing it, and the bridge's `popped` are kept in
  `client/desktop/src/os-window/popped.ts`, a service over the windows
  (`os-window/windows.ts`): only the main window's page pops a Pane out,
  it hears which there are each time they change and keeps each Pane's
  place, and what a popped Pane asks (to open a Pane beside it, to run an
  action) goes to the main window's page. That window comes to the front
  unless a Task opens a tab in its own Group (`group`, #4839). They are
  the main window's: they close as it closes, or hides on macOS.
- **A port of another machine opens here on the Person's click.** A web
  address of another machine's own computer, as `localhost:3000` in an
  arc reply, a terminal or a file, opens through a forward of that port
  (ADR 0120, decision 2): the window's `link.open` asks the device's
  `forward_port` (`hostForward` on the bridge), and main has this
  machine's engine run one more ssh to that machine, loopback to loopback
  (`network.open_port`; `client/desktop/src/forward.ts`). It takes the
  same port here when that is free, so a page that names its own address
  works unchanged, else the next free one, and a toast says which. The
  forward lasts while that machine is live, and a click while it is away
  says so at once. A device with no `forward_port`, as a web page, says
  whose the address is and offers it to copy.

## Checks

- **One layout.** The desktop architecture test checks that neither a
  launch option nor the page can restore the old shell (#5010). In
  `e2e/next-default.spec.ts` a device with the retired preference opens
  the same Task and tabs again. `e2e/keys.spec.ts` and `e2e/motion.spec.ts`
  measure the live card, including a change between two Tasks.
  GitHub's runners are not alike: `keys.spec.ts` holds a key's ms by how
  slow the runner is, which `e2e/yardstick.ts` times (#5849).

- **A file for each subject.** An end-to-end test goes in its subject's
  file in `e2e/`: `calls.spec.ts` (toasts, sounds, the bell),
  `composer-text.spec.ts`, `modes.spec.ts`. `window.spec.ts` is the
  window's start and its engine's end. What two files use is in
  `e2e/window.ts`. The desktop architecture test holds that no file
  passes 2,000 lines but the two it lists (#2924).

- **The page under test.** `e2e/window.ts` sets `BANDA_PAGE_FILES` to this
  checkout's `client/web/dist`. A shared engine may have been compiled
  elsewhere. `door.spec.ts` checks that the browser and the desktop load
  the same entry script (#5069).

- **Architecture tests.** Main runs an effect only in `main.ts`, on its
  runtime, and in the two places `client/desktop/src/architecture.test.ts`
  lists with their count and reason (ADR 0020). The bridge does not
  grow: its leaves are counted from `BRIDGE` itself, and those that are a
  function with knowledge, not a window's or a device's nature, are a list
  that only falls, to none (the deep refactor plan's §7, check 7). And
  what the window judges of reaching another machine (which road, live or
  away, its name, what this device keeps of it) is a list of the files
  of main, core and the page that do so, that only falls: the network
  engine owns it (#3045). Main starts no ssh: it makes the arguments of
  a Terminal's (`starts-ssh`, which only falls). The engine brings the
  machines only ssh reaches, tests one, installs Banda on it, stops it and
  opens its ports (#3380). The window asks that engine through
  `network.bring` and the methods in `client/desktop/src/by-ssh.ts`.
