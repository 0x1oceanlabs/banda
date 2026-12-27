# The engine

`engine/` is the one program, `banda`: `banda serve` runs the kernel and
its modules, and every other word of it is a client of that engine, for
people, scripts and Agents.
[The architecture](../docs/architecture.md#processes) is the map this
page is one part of. A change to the program changes this page in the
same PR.

## What it does

- **A Project slow to open.** A Project that takes longer than two
  seconds to open (`SLOW_OPEN` in `kernel/src/project.rs`), its tables'
  steps and what the last boot left picked up, writes one `info` line in
  the engine's log, "a Project took long to open", whether it opened or
  not (`opened`). The line holds the Project's id and the times in
  milliseconds: `total_ms`, the whole open; `steps_ms`, its store opened
  with its tables' steps, and taken back to the copy before an update
  where it is; `recovery_ms`, the outbox's; and `modules_ms`, every
  module's `opened`. A part it did not reach says 0. While an open goes
  on, every 30 seconds (`STILL_OPENS`) a line "a Project still opens"
  says its id and `total_ms`, so one that hangs or that a stop cuts short
  is seen too. The machine's own scope opens this way too, under its own
  id. No line holds a name, path or content. A quicker open writes
  nothing (#3528).
- **One program, `banda`.** `banda serve` runs the engine. It listens
  on 127.0.0.1 only, on the port it listened on last when that is free,
  and writes its port, a fresh secret, its build id, version, channel,
  process and since when it runs to `engine.json` in its state folder, a
  file only this user can read. A second engine with the same state
  folder refuses to start. `banda --version` says its app's name, the
  version, a release's commit and that commit's date, and the build id
  last, as `Banda Dev 0.1763.0 (a1b2c3d, 2026-11-08) (build 16da2821…)`
  (ADR 0086, decision 2; ADR 0092, decision 5; ADR 0141, decision 4): what
  reads the version reads its first line. Three lines after it say the
  contracts' numbers, all compiled in (ADR 0092, decision 6): `protocol
  1`, `app api 1` and `migrations agents 31, files 1, …`, each engine
  part's ledger. `banda status` says that name in `app` of this Banda's
  own engine.
- **The engine's door** (ADR 0124). Beside the API it listens on a second
  port of 127.0.0.1, where a device comes in by its own key
  (`kernel/src/devices.rs`, below): 22632 for Banda and 22633 for Banda
  Dev, so a pipe set up to it finds it after a restart, or any free one
  when that is taken, and any for a build from a checkout.
  `engine.json` and `banda status` say the port, `door`, and the host
  key, `host_key`. The door serves a file's bytes and a page as the API's
  port does, and answers a plain `GET /` with one line, this machine's
  name and its host key, for a person who checks a pipe with `curl`.
  A device holding a session checks the door's signature over its
  hello even after welcome (`src/client/door.rs`). A goodbye revoking
  that session can arrive during a call or between pings (#3036, #5035).
  A machine's own call to leave can still answer after its goodbye.
  To a browser it serves the window's page (`src/page.rs`), one build
  for every Banda, as its own: a file is looked for first in the build's
  `channels/<this Banda's folder>/`, which holds the first file with the
  app's name and theme colour, the manifest and the icons of Banda Dev
  and of a build from a checkout, so two Bandas on one home screen
  differ (ADR 0141, decision 5). A page open since before the engine
  moved finds the files of its own build, those under `assets/`, in the
  copy that ran before, while that copy is in place (#1721).
  The API takes no request a proxy carried: one with `Forwarded`,
  `X-Forwarded-*` or `Tailscale-*`, or whose `Host` is not this
  machine's loopback, is refused, so the owner's secret is taken from no
  network. The network module (`platform/network`) keeps the host key in
  `host.key` and the devices in the network's log, `network.json` (ADR
  0164), in the engine's state, each readable only by its user, and is
  the kernel's devices port.
  `banda devices list | add | remove` is this machine's console:
  `add --self --key …` pairs this machine's own window, and `remove`
  ends a device's sessions at once. `banda devices invite` makes an
  invitation, which lets one device in for five minutes (ADR 0152), and
  prints its id: `banda call network.invitation` reads its link by that,
  as the command's receipt keeps no secret.
- **A Task moving to another machine** (ADRs 0125, 0150 and 0209) takes its
  side chats in one move. After `agents.leave_task` succeeds, `src/reach.rs`
  calls `browser.left` for the Task's Agent and each side chat's Agent.
  A refused move leaves their tabs open.
- **A Project moving to another machine** (ADR 0184, decision 7) goes by the
  same road. As that machine leaves the network meanwhile, by whichever
  machine's gesture, the move ends, a piece on its way too (one still packing
  ends once its file is made), and the Project is here as it was; none begins
  to a machine the network removed. Once that machine was asked to land it
  (`projects.arrive`), the move goes through: only its word says whether it
  landed, and with none the Project stays fenced here.
- **The engine is the machine's, and outlives the window** (ADR 0086,
  decisions 1 and 3). On Linux it is a systemd user unit of the Person's
  session, `<folder>-engine` (`banda-engine`, `banda-dev-engine`; a state
  folder other than the default adds a short hash of it). Any client
  starts it when no engine answers: the window, and every command that
  reaches the engine, then waits for it while its unit runs, for up to
  two minutes, as it opens its Projects first. While "Start Banda at
  login" (`machine.toml`'s `start-at-login`, on by default) is on, the
  default state folder's unit is a file,
  `~/.config/systemd/user/<folder>-engine.service`, enabled with a link
  in `default.target.wants`, so the user manager starts it at login, and
  from boot where linger is on (ADR 0086, step 8); a client writes it and
  starts it with `systemctl --user start`, and the engine rewrites it with
  its own program each time it starts, and takes it away once the setting
  goes off (`engine/src/service/unit_file.rs`). Otherwise, and for a
  test's, a trial's or a checkout's engine, it is started with
  `systemd-run --user`, a transient unit. What the starter's session
  lends it, below, goes in a drop-in under the runtime folder, never in
  the file, so a boot never hands it a display or ssh agent that has
  gone. `banda stop` stops the unit and leaves it enabled. It gets the user manager's environment, never its
  starter's, but for Banda's own `BANDA_*` variables (never an Agent's
  pass or Project), the places its starter set or its XDG folders moved,
  the session's display and ssh agent where the manager lacks them, and
  PATH from the login shell, asked with the manager's PATH, before the
  manager's. Where the engine lacks the session's display or ssh agent,
  as one started at login before the desktop told the user manager of
  them, each Harness and Terminal it starts outside the fence gets them
  as the manager says them then: the display whole, where the engine has
  none (`service::lent`). The unit has `OOMPolicy=continue` and `KillMode=mixed`:
  SIGTERM goes to the engine, which lets the Turns that run end for 8 s
  while no new one starts (`serve::drained`, ADR 0086, decision 6), then
  stops its Harnesses and Terminals, and what is left is killed after
  15 s. An engine that crashed starts
  again (`Restart=on-failure`), but not after three crashes in a minute.
  The engine raises its soft limit on open files to the hard one, as the
  window's child had it (`engine/src/service.rs`). On macOS it is a
  launchd job in the Person's gui domain, `<bundle id>.engine`
  (`so.banda.dev.engine`), whose plist is in `~/Library/LaunchAgents`
  while "Start Banda at login" (`machine.toml`'s `start-at-login`, on by
  default) is on, so launchd starts it at login, and in the state folder
  while it is off; a client writes the plist where the setting says and
  loads it, and the engine moves it as the setting changes. launchd
  starts it again unless it exited 0; it has `ProcessType` Interactive
  and 15 s to stop on SIGTERM, and raises its soft limit on open files
  from launchd's 256 to 10240. Its plist names no PATH: started by
  launchd, the engine asks the login shell for one and starts itself
  again with it, without launchd's `XPC_SERVICE_NAME`. It stops with
  exit 0 where another engine holds its lock, or at the third start
  after a crash within a minute, as launchd has no limit of its own
  (`engine/src/service/launchd.rs`). Another machine's window starts the
  job too, over ssh, while the Person is logged in at the Mac's screen,
  locked or not, so the engine runs in that session as if started there;
  with nobody logged in, it starts none and exits 75, and that window
  tries again (`engine/src/control.rs`).
  Where neither answers (a Mac with nobody logged in at its screen;
  Windows, until its own; a container; CI), or the unit or the job does
  not start, the engine is this machine's window's child, as before, and
  the log and `banda status` (`child`) say why; so is a checkout's,
  Banda Local, unless `BANDA_ENGINE_AS=service`. Off Linux, another
  machine's window never gets the engine as its child. `banda status`
  says whether it runs, since when and its build; it names its unit, or
  job, only as that unit's own process. `banda stop` is Quit Banda: it asks first while
  Agents work, or a command runs in a terminal (`--force` does not), refuses an Agent's pass, and stops
  an engine that does not answer too. An engine of another build, which
  shares no protocol with this one, says so, and runs until Banda quits;
  an update stops the engine as it restarts the window, until the engine
  updates by itself (plan step 6).
- **The bar outside the window reads `banda status`** (ADR 0086,
  decision 4; `engine/src/status.rs`). It prints one JSON line,
  `EngineStatus` in the contract: whether the engine runs, its version,
  build and channel, what this machine is, and `agents`, who works and
  who waits on this machine alone, by the agents module's rule
  (`apps/agents/engine/src/counts.rs`), the bar's counter (ADR 0035) as
  the window has it, over the Projects the window shows: a Thread asleep
  under a Later or archived is not counted. `working`, `waiting`,
  `asking` and `done` are the bar's counts of those names (`[bar]
  counts`): `asking` is what asks its Person or failed, `failed` is how
  many of those failed, which turns it red, and `waiting` is `asking`,
  `done`, and what woke from Later by itself while its Person has not
  seen it wake, which has its own row's `calls`, `woke`, and no count
  of its own. A row's `stands` is where its Task stands, as the agents
  module says it (`Stands`, ADR 0169): `stand` its Person's `turn`,
  `working` or `waits_on` (ADR 0168), and `calls`, in their turn, why.
  Its `opens` is what the page's `pane.pick` takes to go there. `threads` are the rows of the panel, what waits first, the one
  that waited longest first, then what works by when it began. Where it
  cannot read what the engine lists, as from an engine of another build,
  it leaves `agents` out rather than say nobody works. It starts no
  engine: with none, `{"running":false}` and what the machine is, exit 0.
  `--follow` prints the line again on each change, the current one first:
  it reads a Project's list again on each fact that may change it, the
  Projects on the kernel's `changed` in this machine's log (ADR 0127),
  and counts again as a Later's time comes. At rest it asks the engine
  nothing; what the engine refused it tries again 2 s later, and a
  Project whose Tasks stay refused, or its App off past a minute, each
  4 s and on a `changed` of the Projects, as what ends a refusal (an App
  turned on, a role) says no fact it follows (#5030). What a newer engine
  says in words it does not read, it reads again each 10 s (#5171). It runs
  until its reader goes, or with `--with-parent` until its stdin closes,
  as the window's children do:
  a bar that starts it so keeps stdin open (Quickshell's `Process`:
  `stdinEnabled`). With no engine, and once one goes, it says so and
  looks for one each second, so a widget keeps one process, shows no
  icon, and picks Banda up as it starts. Under an Agent's pass, `banda
  status` leaves `agents` out, and `--follow` is refused. With `--host`,
  the line is what that machine's engine says in its welcome, with no
  `system`: the system is this machine's alone (#3761). A line, folded:

  ```json
  {"running":true,"protocol":1,"protocols":{"min":1,"max":1},"version":"0.4.0-dev.131","build":"dfbad2fa…",
   "channel":"dev","since":1794266364499,"pid":3565498,"unit":"banda-dev-engine",
   "fence":{"fence":"holds","layers":["namespaces","landlock"]},
   "system":"Omarchy 4.5.0","named":{"name":"arc","icon":"laptop"},
   "agents":{"working":1,"waiting":2,"asking":1,"failed":0,"done":1,"threads":[
     {"thread":"01a1c29c-…","title":"Run the tests?","project":"01a1c29c-…","project_name":"banda","stands":{"stand":"turn","calls":"asking"},"opens":{"project":"01a1c29c-…","pane":{…}}},
     {"thread":"01a1c29c-…","title":"Tidy the docs","project":"01a1c29c-…","project_name":"No Project","stands":{"stand":"turn","calls":"done"},"opens":{…}},
     {"thread":"01a1c29c-…","title":"Port the menu","project":"01a1c29c-…","project_name":"banda","stands":{"stand":"working"},"opens":{…}}]}}
  ```

- **It keeps its machine from idle sleep while its Agents work**
  (ADR 0097): from the first Turn that starts, in any Project, until 10
  minutes after the last one ends, while on power if the Person set
  `machine.toml`'s `awake-plugged-in`, and by their hand until what
  `awake-until` says. Each running Turn holds one of the
  kernel's counted guards (`kernel/src/working.rs`), and the engine holds
  one hold by the system's own means: a power assertion on macOS,
  logind's `idle` and `sleep` locks on Linux, none yet on Windows
  (`platform/machines/engine/src/awake.rs`). It never changes the
  system's power settings, and the system lets the hold go as the engine
  ends.
- **It knows how the last run left, and is whole before clients find it**
  (`engine/src/run.rs`). `run.json` in its state says on which port the
  engine listens, and how it left: `stopping` as soon as it is asked to
  stop, as it opens too, and `stopped` once it has. An engine that finds
  neither word keeps a crash as a Problem before it opens anything; one
  killed while it stopped as asked left as asked. On macOS, where no unit
  stops what an engine leaves, the engine keeps a note of each Harness's
  program and Terminal while it runs (`children.json`), but a Terminal
  in the holder, which the next engine takes up (ADR 0175), and the next
  one, unless the run before said `stopped`, stops what is left of them
  before it starts anything: what is still in their process groups (a
  Terminal's: its session) and under them, never the window, and none of
  a note whose number another process has taken. TERM, up to 3 s, then
  KILL (`engine/src/children.rs`). An `engine.json` it
  finds is the run before's, and goes as soon as it takes the lock. It
  opens every Project, with its modules' migrations and the outbox's
  recovery, and only then writes `engine.json`, so no client finds it
  half started. Meanwhile it writes the kernel's beat of a store it steps
  to `opening.json` beside it, for an update's guard (#3373):
  `{"version": "<its version>", "beat": <ms since the epoch>}`, written
  whole each 5 s the beat moved while it opens, and never removed
  ([the updates' guard](../platform/updates/README.md)). A client waits
  3 s at most for the engine it names to say welcome.
- **The look is the window's machine's** (ADR 0007). `banda look`
  reads Omarchy's theme, Hyprland's windows and `~/.config/banda/look.toml`
  and prints the CSS variables as JSON, with no engine; `--follow` prints
  each change, and `check` names a broken file's line. The machine's
  engine serves the same look, to the desktop window on it and to a
  device with no files of its own
  (ADR 0146; [`platform/look`](../platform/look/README.md)). The theme is
  `platform/theme`'s: where a theme is found and what it extends, its
  palette worked into tokens, its fonts, the wallpaper and Hyprland's
  windows; `platform/look` reads a theme's shape and lays the Person's
  files over it (ADR 0100). A theme is a `theme.toml`, light and dark
  inside (ADR 0080); Omarchy's `colors.toml` still reads as colours.
  The look's `[sound]` says which sounds the window plays (ADR 0009) and
  its `[notify]` where the window tells of a call (ADR 0011); the look's
  layers apply to them as to every other key. The sidebar's arrangement
  comes with it (ADR 0008): `~/.config/banda/sidebar.toml` over the
  defaults. The view menu writes its keys into the file through
  `banda settings set`. The browser's
  `~/.config/banda/browser.toml` comes with it too (ADR 0013), and the
  browser's switch and its pins ask the desktop to write `tabs` and
  `pinned` into it, through `banda settings set`; its `blocker` turns
  the desktop's ad blocker (`apps/browser/desktop/src/blocker.ts`) on and off.
  The agents module's
  `agents.toml`, what Enter does in the composer and whether Agents
  sign what they publish (`signature`, `co-author`), comes with it the same
  way (ADR 0016), and so does the Tiling's `tiling.toml` (ADR 0127,
  decision 4): the Flow, a column's widths (`[columns]`: a new column's,
  one alone, the steps, a Pane's heights, stack or Deck), and rules by
  kind of Pane, each a new column's
  width and where the kind opens when no one named a place. The
  `workspaces` module reads that file as a Pane opens, so `placing`
  decides by it for the window, an Agent and `banda` alike; the page
  takes the same file from the look for what it draws ahead. The file's
  `flow` says how the engine places, `free` or `row`; Solo is a view of
  the row and each device's own, kept in the window's storage and written
  to no file, and `flow = "solo"` is the Person's default, for a device
  that has not chosen (ADR 0127, decision 3; `tiling/flow.ts`). The
  widths are `tiling.toml`'s `[columns]`; `look.toml`'s `[columns]` keeps
  what is a screen's and a mouse's, `center`, `min` and `snap`, and the
  page draws by the two joined (`columnsOf`, `client/web/src/look.ts`). The settings Pane writes every file through `banda
  settings set` too; nothing else the page asks of Node writes a file. A Pane reads its part of the look
  through `@banda/ui/lib/look`. Each file says whose copy it is, and each
  of its top-level keys that is another's (ADR 0101, decision 3), in its
  `SettingsFile` and as `x-class` in its schema: the shared, the device's,
  or the machine's. Settings says it under a file's rows, with where the
  file is (`client/web/src/settings/whose.ts`).
  The machine's part (`machine.toml`, `harnesses.toml`, `sharing.toml`,
  `agents.toml`'s `[start]`, `browser.toml`'s `[agents]`, `files.toml`'s
  `pinned`) is read through that machine's engine, `settings.read`,
  and `settings.changed` says as it changes (asked by their old names,
  `keys.settings_*`, which an engine of another build knows), so a window of another
  device shows that machine's; nothing else of a file leaves its device
  (ADR 0106, decision 7). Settings shows it under "Settings for: This Mac
  / arc", a switch under the crumb in each section with a part of the
  machine's but Machines, set to the machine of the Pane it was opened
  from (`SettingsArgs.on`). General, Projects and Problems switch too:
  they show what a machine's engine keeps, in no file (`Section.machine`,
  `switches`; ADR 0124). The page follows a machine's files in one hook,
  `useMachineFiles` (`@banda/ui/hooks/use-machine-files`), which the
  machine's rows read through `useMachineSettings`; a section writes through one door, its rows and
  its Body alike (`writerOf`): a key of the machine's through the engine
  of the machine shown (`settings.set`), this machine's too, and the
  rest to this device's files. The section's own Body and Foot take that engine and
  act for that machine through the router, and the rest say "on this
  Mac": so Look into it on arc's Problem starts its Thread on arc, and
  Locate, which picks with this device's picker, says "Not on arc yet".
  While that machine is away its pill shows
  and a change is refused at once; its file shows its path there, with
  Copy, in place of Open file. Files on arc reads and pins arc's
  `pinned` the same way (`apps/files/pane/src/pins.ts`); a pin, on
  arc or here, reads its machine's list first, one pin of a window's after
  another, so none it had is lost.
- **The Banda skill is text for Agents** (ADR 0012). `banda skill`
  prints its core, `banda skill <topic>` a topic, and
  `banda skill --export <folder>` writes an Agent Skills folder, named
  `banda` as the format asks (in `<folder>/banda` unless `<folder>` is
  so named), and prints where. Each
  part of Banda writes its topics in a `skill/` folder beside its code,
  and `platform/skill` gathers them when it is built; a topic may include a
  file the part ships, such as `platform/look/sidebar.toml`.
- **An Agent reaches Banda through `banda mcp`** (ADR 0019). The agents
  module hands it to every ACP session it opens (`session/new`, `load`
  and `resume`), as a stdio MCP server named `banda`, with two
  variables: `BANDA_TOKEN`, a new pass for the session's Agent, and
  `BANDA_ENGINE`, where the API listens. It is a pipe: MCP on stdio, one
  JSON-RPC message per line, written on `serde_json`, and the engine's API
  on the other side. Its calls name no Project, so they run in the pass's.
  They go over one connection, in the order they came, and each is
  answered as the engine ends it: calls sent together do not wait for
  each other, and `ping` is answered at once. What waited as the engine
  broke off goes first on the next connection, in the order it was sent.
  A call its client cancels (`notifications/cancelled`) is let go and
  gets no answer; what the engine began is not undone (ADR 0173,
  decision 3).
  What is no request is answered so (`-32600`): a request with no
  `method`, and each request of a batch, which MCP has not had since
  2025-06-18. A call that names no tool is its client's error
  (`-32602`); one whose `arguments` are no object is the tool's answer,
  marked as an error. None of these reaches the engine.
  Its tools are `projects.tools`, read once as it connects: the module
  methods marked `tool` in their `methods!` tables, but those marked
  `seldom` too: what an Agent does seldom, accounts and sign-in, keys and
  settings, is a command of `banda` by the tool's name under its pass, and
  a call by that name says so and does nothing (ADR 0173, decision 4).
  A client that names itself `codex…` as it says `initialize` keeps them
  as tools: Codex's sandbox lets its shell open no socket (#2608), and it
  loads a tool's definition only as it looks for one.
  What it lists of a
  tool comes from that line: a tool whose method reads is `readOnlyHint`
  (ADR 0173, decisions 1 and 2), which a client may run beside others,
  so what must follow a read is sent after its answer. One whose line says
  `harmless`, as `ask`, says `destructiveHint: false` and
  `openWorldHint: false`, and Codex asks for no approval of it (ADR 0219). One the skill's
  brief names in backticks, as `plan`, is kept loaded by a client that
  puts off the rest (Claude Code's `anthropic/alwaysLoad`; #2418). The
  definitions have a budget, 32.7 KB in all and 3.1 KB a tool, which the
  engine's test holds and which only falls (ADR 0173, decision 5). A
  method that acts and is no tool says why in one list, which a test of
  `src/apps.rs` holds: the Person's alone, the window's own, or called
  with `banda call` (ADR 0173, decision 7). Who may call each method is
  one row of `src/rights.tsv`, for a reviewer to read in a diff: its
  right, whether it acts, its kind, its tool, and whether a pass and a
  guest reach it. A test of `src/apps.rs` writes it from every
  `methods!` line and fails once when it changed: commit what it wrote.
  What a viewer is answered by each `Read` method is a row of
  `src/viewer.tsv`, written by hand as its head says: a test there fails
  until a new one has its row (#3402).
  A call by
  a name a tool had (`was`) runs that tool, unless another has the name
  now (ADR 0138, decision 5). It adds two it answers itself: `skill`,
  from the Banda skill, and, among the seldom, `follow`, a page of the
  Project's log (`src/mcp/follow.rs`): what `banda follow` prints under
  the same pass, by the same subscription, so who is told which event is
  the kernel's one rule. It ends where the engine says it caught up
  (`passed`), or at 200 events or 40 KB, and says the place to go on
  from. Its
  `instructions` are the skill's brief, its core's sections marked for it
  (`<!-- brief -->` in `platform/skill/SKILL.md`, ADR 0165), under
  the 4,096 characters Claude Code keeps of them; the core and its topics
  come through `skill` (ADR 0037, decision 7). To a session that took the
  brief as its system prompt (ADR 0165), the engine starts it as
  `banda mcp --prompted`, and its `instructions` say only what Banda is. Each tool call carries a
  command ID derived from the session, new each time `banda mcp` starts
  or its client says `initialize`, and the request's ID
  (`CommandId::derive`). A tool whose method is a command keeps a receipt
  under it: a request sent again, by its client or by `banda mcp` as it
  connects again once to an engine that broke off, gets the first answer
  and runs nothing again (ADR 0082, decision 4). Any other tool, a
  `call`, keeps no receipt, so `banda mcp` never sends it again: one the
  engine broke off on is answered that it may have run, and the Agent
  looks before it calls again. Each tool's kind comes in
  `projects.tools`, from its line in `methods!`. A refused or malformed
  call is a tool result marked `isError`, with the refusal and that
  nothing was done; only an engine that does not answer is a JSON-RPC
  error.
- **An Agent's `banda` acts under its pass.** The shells an Agent runs
  commands in get `BANDA_TOKEN` and `BANDA_ENGINE` too. Each Harness
  process carries a pass its Agents share, of an Agent no one Thread
  names, made once per Project and Harness entry in a run of the engine
  (it outlives the processes, until the Project closes): in its
  environment, and for Codex in `CODEX_CONFIG` as
  `shell_environment_policy.set`. A Harness that takes variables for each
  session's shell gives a Thread's session its own pass over it, the one
  its `banda mcp` has: Claude Code's adapter, through
  `_meta.claudeCode.options.env`. The kernel walls each pass in its
  Project. With `BANDA_ENGINE` set, every CLI command that connects to the
  engine says hello there with the pass in `BANDA_TOKEN`; it does nothing
  without one, nor when `BANDA_STATE` names another engine, and a pass the
  engine does not know is refused in words that say so. A pass outlives
  an engine restart (below), and the engine listens where it did, so the
  address in `BANDA_ENGINE` stays. The pass says who
  calls, and is no wall: what runs in the shell runs as the Person (ADR
  0019, decision 2), as the mode menu says of Full access.
- **Inside Banda, `banda` is the Banda one is in** (ADR 0141, decision
  4). Each program the engine starts for a Project, a terminal's, a
  Harness's or an act's, finds the folder of the engine's own program
  first on its PATH, and reads that program's path in `BANDA_BIN`: its
  environment says both, in one place (`Fenced::banda`, the kernel's
  `host::inside`), and no App does. `BANDA_BIN` holds where a shell's rc
  file puts `~/.local/bin` first again: a Banda's command there runs the
  program it names (`client/desktop`'s `entry.ts`). In Banda Dev's, the
  engine puts `banda-dev` beside its own copy as it starts, a link to
  `banda` (`places::also_named`), so both names are that Banda there; not
  on Windows yet (#1978). An engine's service drops its starter's
  `BANDA_BIN`, and what any engine starts for a Project is told its own.
- **`banda methods [<name>]`** says what `banda call` can ask
  (`src/methods.rs`; ADR 0171, decisions 1 and 2): with no name a line a
  method, its name, kind, whether it reads or acts, its tool and what it
  is about, tab-separated, or `--json`; with a module's name that
  module's; with a method's or a tool's, one JSON object with what it is
  about, the JSON Schema of what it takes (`takes`) and a call to start
  from (`example`). It reads the `methods!` tables built into the
  program and the installed Apps' folders, and needs no engine: where
  Banda's data is out of reach, as behind the fence, it lists no
  installed App's. A name is taken as a whole method's, then a module's,
  then a tool's, by any name the tool had. Every method of Banda's own
  says what it takes, as its table keeps a schema for each line; an App
  from a folder says it for its tools. A tool's schema is an Agent's
  view: a field the tool hides, as `agents.send`'s `steer`, is not in it.
- **`banda call --copy <name>`** names a Copy of the call's Project
  (ADR 0145): the method acts in the Copy's folder, as `banda call
  git.status --project <id> --copy <name>` reads the Copy's changes.
  `projects.copy` makes one and `projects.copies` lists them. Run by an
  Agent's shell in a Copy of its Project (`~/Banda/copies/<project>/<name>`),
  under its Harness's pass, which names none, every `banda` call of a
  Project's module names that Copy when it names no other (`client.rs`,
  `here`, by the kernel's `copy_at`). To act in the Project's own folder,
  run it from outside the Copy.
- **`banda <tool> [flags]`** is a command for each line of the
  `methods!` tables marked `tool`, by the tool's name (`src/command.rs`;
  ADR 0171, decision 3): `banda tasks --scope person`, `banda send --task
  <id> --text hello`, `banda later --after 30m`. Its flags are the fields
  of the tool's schema, `-` for `_` too: one that is true or false takes
  no value, a list is given once for each item, and what is neither
  words nor a number is JSON, as a list given whole. `banda <tool>
  --help` lists them, with every tool's own: `--project`, `--command
  <id>`, which repeats a command safely, and `--params '<json>'`, fields
  as one object, for one the tool hides from an Agent, as `later`'s
  `someday`. It prints the answer, bare. No line is written for a tool: a new mark
  gives a command, and a test holds that no file names a method by hand
  that did not before (`BY_HAND`, whose counts only fall). A command of
  the CLI's own wins its name over a tool's, as `act` and `problems`.
  Under an Agent's pass it is asked in the Agent's Project, as its tools
  are, and a `project` field is the tool's to read; a Person names the
  Project with `--project`, which is the tool's field too where it has
  one. A Person's `send` is their message in the Task; `tell` and `wait`
  are an Agent's, until a named pass gives an Agent outside Banda a
  name.
- **`banda call <method> ['<params>']`** takes the method's parameters
  as a JSON object after its name, `banda call agents.task
  '{"task": "<id>"}'`, or by name, `--params '<params>'`; none is `{}`.
  A parameter the method does not take is refused by its name, for the
  CLI, an Agent's tools and the window: their session asks the engine to
  read strictly, with `strict` in its `hello`, here and at the door (ADR
  0171, decision 4; ADR 0183, decision 9). An engine from before ADR 0183
  reads none at its door. Not yet strict: the window's own
  `window.*`, an App from a folder, whose schema decides, a field
  beside a flattened one (`workspaces.open`'s `place`), and a list
  given for an object inside the parameters, which serde reads as its
  fields in order: only the parameters whole are refused as a list.
  The refusal names it, and a method that is none, as `unknown`; a
  client newer than the engine, by the version its welcome said, says
  then which Banda to update, in the kernel's words (`methods::older`,
  generated as `OLDER`; ADR 0183, decision 4).
- **The CLI prints JSON.** `banda call <method>` prints `{"ok": …}`, as
  `banda project add <path>` does with the Project it added.
  `banda follow` prints events, one per line, and `banda call` of a
  stream its pieces, bare, one per line too (`Client::hear`). Both end
  with `--count <lines>`, or `--until-idle[=<seconds>]` once none came
  for so long (`client::Until`); with neither, when the engine ends
  them. The engine says what is a stream: a call it refuses as one
  (its `wants` is `stream`) is heard, and one asked to end is heard at
  once, so the engine refuses what is none. A refusal is read before
  any end is counted.
- **`banda --help`** lists the commands in groups, a line each, on one
  screen (`src/help.rs`): what an Agent or a Person asks Banda, the
  window's, the machine's for its Person, and what Banda runs itself. A
  line is the first paragraph of the command's own `///`, so that is
  short; `banda <command> --help` says the whole, and ends with the
  example its line in `help.rs` has. A command in no group fails that
  file's test. `--host` is said there once, and in no command's help.
- **The CLI speaks with one voice** (`src/said.rs`; ADR 0171, decisions 5
  and 6). stdout holds only a command's result. When the engine refuses
  the call, the hello or the follow, the CLI says
  `{"error": {"code", "message"}}` on stderr, on a line of its own, and
  exits by the refusal's code: 4 `not_found`, 5 `forbidden`, 6
  `conflict`, 7 `may_have_run` or a newer Banda's code this one does not
  know, 1 any other. A wrong command line, or a
  CLI that cannot do its part, says so on stderr and exits 2; no engine
  that answers, 69. A refusal names the next step (decision 7): the
  kernel's strict read says the fields the method takes and `banda
  methods <name>`, and to the engine's words that a name is no method
  `banda call` adds the methods near it (`methods::next_step`). A call
  that broke off names the command ID that
  repeats it safely. A reader that went away, as `head`, ends the
  command quietly. Nothing but `said.rs` prints a result: its test holds
  it, and lists the few files that write stdout themselves, each with
  its reason.
  `banda start`, `status`, `stop` and `devices` end as they always did,
  the refusal on stdout with exit 1 and 2 for no engine: another
  machine's engine runs them over ssh as it brings this one for its window
  or its CLI with `network.bring`. It reads the line and the code
  (`platform/network/engine/src/ssh.rs`) and may be of an older build.
  69 is for an engine that does not run or answer here. A command that
  could not start it, or reach another machine, exits 2.
