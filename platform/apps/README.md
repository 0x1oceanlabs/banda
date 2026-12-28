# The apps module

`platform/apps`: the Apps on this machine, and the Apps a Person's Agent
writes as a folder. [The architecture](../../docs/architecture.md#modules)
is the map this page is one part of. A change to this part changes this
page in the same PR.

## What it does

The apps module (`platform/apps`) is the machine's: it holds the Apps on
this machine (ADR 0126).

- `apps.describe` answers every App and platform part the engine runs,
  each with its methods, as the engine's scan of their manifests found
  them, and with the events an App from a folder declares: name, `about`,
  `major`, the JSON Schema of its `payload`, and `published`. `apps.app
  {id}` answers one of them, some 1 KB where the list is over 100: the
  tool `describe_app` in Codex, and a command elsewhere (ADR 0173,
  decision 4). What the events were is the Project's log's to say: `banda
  follow`, and the tool `follow`.
- **A check holds App API 1** (ADR 0147, decision 1). Whether it stands
  is said once, in the ADRs' index: 0147 is proposed.
  What an App from a folder is written to, below, is `api = 1`: within it
  Banda only adds a key, a need, a kind, a node or a property. The Apps of
  the module's tests (`engine/tests/folders/`) are its goldens, which
  install and answer as they are: `engine/tests/goldens.rs` names each
  with a digest of its files. A golden changes only with its line there,
  and the PR says whether it gained what the API gained or Banda broke
  API 1, which is Roma's call first.
- **An App from a folder.** A Person's Agent writes an App as plain files:
  `app.toml` (its id, name, about, version, `api`, `entry` and `scope`),
  `methods.json` (its methods as data: each with its `kind`, `call` or
  `command`, its `right`, `about` in words and `params`, a JSON Schema),
  `migrations/001.sql`, `002.sql`, … (its tables, one step a file) and its
  entry, the code a worker runs. Each method is an Agent's tool,
  `<app>_<method>`, unless it says `"tool": false`. A call's params are
  held to that schema before the App's code runs (its `type`, `enum`,
  `required`, `properties`, `additionalProperties: false` and `items`),
  and refused `invalid` with where they do not fit.
- **An App's data is each Project's.** `scope` in `app.toml` is
  `"project"` when unsaid. `"machine"`, tables once on the machine, is
  refused by name until an App asks for it (ADR 0147, decision 5); a
  Banda older than this one refuses the key, so an App leaves it out.
- **`apps.install {folder}`** reads the folder, checks it and says what is
  wrong by its file, then installs it in three steps, so the engine never
  runs a copy it did not take. It copies the folder into Banda's data, a
  folder of its own for each install (`apps/<id>/<when>/`); the engine
  takes the App from there; and only then does `apps/<id>/installed.json`
  name that copy, with who installed it. Refused, the copy goes and the
  App installed before runs on as it was. The copy it ran from before goes
  once the new one is kept, and one install or removal is done before
  the next begins. An id the engine runs or the kernel keeps is
  refused, and so is a tool's name another tool has. It writes the fact
  `installed` in the machine's log, and a removal `removed`: both are
  declared once, with what each says, in `engine/src/fact.rs`'s `facts!`,
  which the contract carries.
- **`apps.install {git, rev?, folder?}`** installs from a git repository
  (ADR 0148, decision 1). The machine's git fetches one commit of it into
  `apps/.fetched/`, as Banda's own bookkeeping runs git: no hook, no
  filter, no submodule, and nobody is asked for a password. `rev` is a
  branch, a tag or a commit, and what the repository calls HEAD when left
  out; `folder` is the App's folder in the repository, its root when left
  out, and never outside it. From there it is installed as a folder is,
  and what was fetched goes. `installed.json` keeps the address, the
  `rev` asked for and the commit. The same `git`, `rev` and `folder`
  again is the update: with the commit that is installed and runs,
  nothing is installed. `banda app update <id>` is that call, and nothing
  updates by itself. An address that carries a name or a token is
  refused, for the address is kept and listed with the App. An Agent's
  is an https or ssh address: a repository on this disk would be a
  folder outside its Project.
- **Settings** (ADR 0148, decision 3). `[settings.<name>]` in `app.toml`,
  with its `about` and `secret = true` for a key, is what only the Person
  knows. `apps.install` takes them as `settings`, by name, and refuses an
  install that lacks one, with what each is; one that is left out keeps
  the value it had. They are kept in `apps/<id>/settings.json`, for the
  Person's user alone to read, beside the copies and in none. `apps.set
  {id, name, value}` gives another value, and is the Person's call, not a
  pass's: an Agent that installs gives the settings the App has none of,
  and one the Person gave is refused it. `apps.installed` says each with
  its value, and no secret's; a value given as a secret is asked for
  again when the App installed later asks for it as none. `[web]` reads
  one as its address; `[mcp]` will.
  The window shows them in Settings → Installed Apps
  (`pane/src/Settings.tsx`): each App with where it came from, and one
  dialog that gives its settings other values, by `apps.set`.
- **A look before an install.** `apps.look {folder | git, rev}` reads an
  App where it is and installs nothing: what it is, what it asks for
  (with what an App of its id installed already was given), whether it
  shows a site, runs code and keeps data, the commit that was read, and
  the version installed now. It refuses what an install would, in the
  same words. It is the Person's call: an Agent installs, and reads the
  refusal. Add App… in Settings → Installed Apps asks it for a git
  address, shows the answer with the App's settings as fields, and
  installs by `apps.install` with `at`, the commit that was read: a
  repository that has another by then is refused, so what is installed
  is what was shown. Each setting says whether it is `given`, which is
  all a secret says.
- **A site** (ADR 0148, decision 4). `[web]` in `app.toml` holds
  `address`: an `http` or `https` address written there, or `{ setting =
  "server" }`, a setting of the App's that is no secret, whose value is
  held to an address as it is given. An App with a `[web]` and no `entry`
  is a site alone: it has no `methods.json` and no `migrations/`, the
  kernel takes it as a module with no method, and no worker starts for
  it. `apps.installed` says its address as `web`, which is what a window
  shows in the App's Pane; the engine fetches nothing from it. `[web]`
  has no other key yet: the ADR's `scope` is the address's own origin
  until an App asks for another.
- **An MCP server** (ADR 0148, decision 5). `[mcp]` in `app.toml` holds
  `command` and `args`: a program the engine starts on the machine, in the
  App's copy, behind the fence where it holds and with no pass of
  Banda's. The engine is its one client and speaks MCP with it on its
  stdin and stdout (`engine/src/server.rs`), asking for tools alone: it
  tells the server it has no roots, sampling or elicitation. As the App
  is installed its server is started once and asked for its tools, which
  are kept with the install and are the App's methods from then:
  `<app>.<tool>`, each an Agent's tool `<app>_<tool>` in `banda mcp`,
  with the server's description and schema. One that says it only reads
  (`readOnlyHint`) needs the right to read, the rest to write, and
  `banda mcp` lists it to the Agent's client as reading, as it lists an
  App's view and its call that needs only to read; a tool
  whose name is not letters, digits, `_` and `-` is left out. One server
  serves the App on a machine, started at the first call of a tool and
  again when it has ended. A tool's text is its answer, its images go on
  as `banda mcp` gives pictures, and a result that says it is an error is
  a refusal in the tool's words. An App may be an MCP server alone, with
  no entry, methods or tables: `engine/tests/folders/echo` is one, and
  `banda app install --mcp <id> -- <command> [args]` writes such a
  folder, `<id>` where it runs, and installs it (decision 6): any MCP
  server is an App by one command, and the folder stays, to change and
  install again. Not
  built yet, and refused by name: `url`, a server at an address, and
  `per = "task"`, one started for each Task. A tool has ten minutes to
  answer: one that does not is refused as one that may have run, and its
  server is let go of. So is an error the server answers a call with,
  but that it has no such tool or that the arguments do not fit, which
  ran nothing. A server whose tools changed says so when its App is
  installed again from its folder; one from a git repository at the
  commit that is installed is not asked again (#2208).
- **Who may.** It needs the right to write, and a pass reaches it: an
  Agent installs from a folder inside its own Project, with no click, for
  the App runs as the Person's user, as the Agent's shell does. The Person
  names any folder, whole.
- `apps.installed` lists them, each with whether the engine runs that
  version yet, and `apps.remove {id}` takes one away; what it kept in
  each Project stays (ADR 0085, decision 6). `banda app install | update |
  list | remove` are these calls, and `banda modules` prints the installed Apps
  after Banda's own.
- **A worker runs it.** As the engine starts, it takes each installed App
  as a module of its own (`Served`): its name is the App's id, its
  migrations the folder's steps, its methods and its tools what
  `methods.json` declares, so the router, the access rule, receipts,
  `banda call` and `banda mcp` treat it as any module. One process serves
  an App on a machine: the engine starts it at the App's first call, with
  the Node Banda carries or the machine has and Banda's own loop
  (`runner.mjs`, which loads the App's entry), behind the fence where it
  holds, and again when it has ended. They talk in lines of JSON on its
  stdin and stdout: a call with its params, who calls and the Project; the
  worker's reads of its own tables, which the engine answers from that
  Project's reader under the App's authorizer; and its answer, or its
  refusal.
- **The engine does the writing.** A command answers its writes and its
  events as data, and the module keeps them in one transaction with the
  command's receipt: each statement under the App's authorizer, so SQL
  that reaches another App's table is refused and nothing of the command
  is kept, and each event by who called. An event is one `methods.json`
  declares, `"kind": "event"` with `about`, its `major` (1 unsaid), the
  JSON Schema of its `payload` and `published` (ADR 0147, decision 4): one
  it does not declare, of another version, or with a payload that does
  not fit refuses the command before anything is written, and the event
  is written with the major declared. A published one a
  Task may wait on (ADR 0217): `Served::manifest` says it to the kernel by
  its name, its major and its `about`, and a Person reads it where the App
  is added, in Installed Apps and in what an install answers (`tells`).
  Within a major a published event's payload only gains fields, and
  an install over the App holds it (`engine/src/fits.rs`): one that lost
  a field, gave one a wider or another type, or let one be left out that
  was `required`, is refused, and so is a major that fell. `apps.look`
  says the same. An earlier `version` of the App is let, so a Person goes
  back from one that is broken. An App removed first is compared with
  nothing, nor is an event the App installed before had ceased to publish. One command of an App runs in a
  Project at a time, from its call to its commit, so what it read is
  still so as its writes land. A call that answers a write is refused.
- **What goes wrong stays in the App**, and the refusal says how far the
  call got. A worker that does not start, for its code does not load, it
  lacks a method `methods.json` declares, or the machine has no Node,
  refuses the App's methods with `app_unavailable` and what it said:
  nothing ran. One that ends before it answers, or does not answer in a
  minute, refuses with `may_have_run`: Banda wrote nothing, and what its
  code did by itself may be done; one that did not answer is let go of,
  and the next call starts another. A refusal its method makes
  (`invalid`, `not_found`, `forbidden`, `conflict`) reaches the caller as
  it is. What its code throws, a write that fails or a call that answers
  a write is `internal`, with its words, for it is the App's to put
  right; but a write its table's own rules refuse is `conflict`.
  `banda app new <id>` writes a folder to start from.
- **Tried before it is installed.** `banda app check <folder>` reads an
  App's folder and tries its steps on a database of its own, in memory,
  as a Project's store would run them (`banda_kernel::try_steps`), with
  no engine and none of its code run. `apps.install` does the same before
  it copies anything, so a step that fails is refused with why, and the
  App installed before goes on as it ran. A step that fails only over
  what a Project holds still turns it off there alone.
- **Where its screen opens** is the Tiling's one sheet (ADR 0135,
  decision 1): its Pane, `apps.view`, declares nothing, so it opens right
  of the Pane in front and takes the focus, and a line of the Person's
  `tiling.toml`, `[rule.apps.view]`, moves it or says how wide. The line
  holds for every App from a folder; a name and a default of its own
  for one App is #1889.
- **Its screen is a view that answers a Tree** (ADR 0062, decision 7).
  A method of kind `view` is a read, routed as a call, whose answer is
  the App's screen as data: a title and nodes of a catalogue
  (`platform/apps/engine/src/tree.rs`, resolved and checked in
  `tree/resolve.rs`): Card, Grid, Tabs, Accordion and
  Dialog hold nodes; Table, List, Chart, Stat, Progress, Badge, Alert,
  Empty, Separator and Markdown show; Form and Button send. A Table's
  row, a List's item and a Link open another of the App's views in the
  screen's place, and the Pane keeps the screens come through, each as
  it was left, for the way back, while it lives. A Table's row
  and a List's item have actions, each one of the App's commands sent at
  once, after a question, or from a form filled from the row. The skill
  (`skill/apps.md`) is the catalogue an Agent writes from, and the deals
  App of the tests (`engine/tests/folders/deals`) uses all of it. The engine reads the Tree before
  any client sees it: a client is trusted and a Tree is not. What it
  gets wrong is `internal`, by where in the Tree and why, and a Tree is
  held to 500 nodes and a Table to 1,000 rows. A control names only one
  of the App's own commands that `methods.json` marks `"ui": true`. A
  Form's fields come from that command's params, so no App writes them
  twice: they come in the order `methods.json` writes them, and `fields`
  chooses among them, orders them or says more of one.
  The Tree carries the place in the Project's log it shows (`at`), taken
  before the view read, so a client follows the App's events from there
  and reads the view again on one. A view is no Agent's tool unless it
  says so.
- **An Agent reads a screen as its Person does** (ADR 0139). Every App
  with a view answers `screen {view, args, rows, from}`, the tool
  `<app>_screen`, unless a method of its own has the name. It asks the
  right to read, so it reads the views that ask no more. Banda reads
  the view as the Pane does and writes its Tree as text
  (`engine/src/screen.rs`), in the Tree's order, a Table and a List a
  page of rows at a time. Beside each control is what it sends: the
  App's tool with its params, those written, those taken from the row
  and those a form's fields fill, and the question it asks the Person
  first. It sends nothing.
- **Agents know the road.** The Banda skill's topic `apps`
  (`platform/apps/skill/apps.md`) says how to write one, with the clients
  App of the module's tests as its example, word for word; the skill's
  core and the brief every session gets point to it.
- **Added while the engine runs.** `apps.install` adds the App to the
  running engine through the kernel's `Registry`, a handle the engine
  makes and the kernel binds as it opens. Every open Project takes the
  module at once: both of its store's connections let it reach its
  tables, and its steps the store has not seen run, as when a Project
  opens; where they fail, or it does not open, it is turned off, there
  alone, and the install answers each such Project in `off`, with why.
  Then what the kernel runs is swapped whole: its modules, its tools and
  the Apps its `welcome` says.
- **Put in the place of itself.** An App installed again is each
  Project's as that Project took it: the Project waits for the calls the
  old one runs there to end, lets none begin, runs the new steps, and
  only then has the new module; the router calls a module, and reads a
  method's right, as the call's Project has it. So the App it replaces
  never writes the tables its steps changed. Its commands keep their
  turns, and its worker is let go of once its last call ends.
  `apps.remove` takes it out the same way, and what it kept stays. Only
  what was added so is replaced or taken away: a module the engine was
  built with keeps its name. What the kernel ends for a module it lets
  go of is its calls: one added so queues no effect, opens no stream and
  starts nothing as it opens. The Apps installed before a start are
  handed to the kernel as it is built, named as added, so their steps
  run as each Project opens.
- **What an App keeps reads without it.** `apps.export {project, app}`
  streams it as lines (ADR 0085, decision 10), read by the kernel
  (`kernel/src/export.rs`) in pieces, each the lines of one file of the
  export: first `app.json`, with the App's ledger and each of its
  tables' CREATE; then `events.ndjson`, its events in the log's order;
  then a `<table>.ndjson` for each table, a row a line by column, bytes
  as `{"$base64": …}`. The last piece is `done`, with each file's count
  of lines: an export without it was cut short, and `banda export`
  fails, as it does where it cannot write a line, naming the file. Its
  tables are those of its prefix and of the ids it had before; a
  full-text index is listed by its CREATE and has no rows there, as it is
  made again from what it indexes. It reads a page at a time, each from
  the last row's key on, so the Project's reads go on beside it. It
  serves Banda's own Apps, and one removed whose data stays; a name that
  neither runs nor left anything there is `not_found`. It is the
  Person's alone; and an App's files are not in it yet.
  `banda export --app <id>` prints each line with its file, and with
  `--to <folder>` writes the export's files there, `done.json` last: a
  folder is whole where that holds the counts. A folder that holds
  something already is refused, as what an export before left there would
  read as this one's. On Windows it does not wait for the disk yet
  (#4847), so a power cut right after may take of what `done.json`
  counts.
- **A session hears its tools change.** `machine.apps` is the kernel's
  stream of the Apps it runs, as the `welcome` lists them: the list now,
  then again at each change. `banda mcp` hears it on a connection of its
  own, reads the tools again and tells its client
  `notifications/tools/list_changed`, so the Agent that installed an App
  calls it in the same Thread.
