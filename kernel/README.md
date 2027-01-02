# The kernel

What every module needs, and nothing a module owns: `kernel/` names no
module. [The architecture](../docs/architecture.md#kernel) is the map
this page is one part of. A change to the kernel changes this page in
the same PR.

## Its parts

The kernel holds only what every module needs, and it names no module.

- **Project.** A folder on disk (a new one goes in `~/Banda/<name>/`) and
  its data in the engine's data folder, `~/.local/share/banda/projects/<id>/`
  (ADR 0026; Banda Dev's is `banda-dev`, a checkout's `banda-local`, ADR
  0033): `project.json`, which names the folder, the Project's SQLite with
  the modules' migrations and the event log, and the modules' files. The
  folder holds the work alone. One engine at a time opens a Project: it holds
  a lock on `projects/<id>/project.lock` while the Project is open, and
  lets it go only once its database's connections closed (on Windows an
  open one locks the next engine out). One that does not open as the
  engine starts is still listed, `closed` with why: a refusal's own words
  (a lock another Banda holds), or a sentence of what is wrong and what
  to do (a full disk, no right to its data), never a raw error, which
  stays in the engine's log. It is refused in those words, and tried
  again every 30 s; one whose folder is gone is `missing` till located
  (`Entry::Closed`, #2820). No Project is made of what a folder holds, a
  `.banda/` in it too: that is anyone's to write. The kernel's own methods
  manage them: `projects.create` makes a
  new folder (none named `scratch` or `copies`, the root's own; the same
  command again, or twice at once, gets the one it made), `projects.add` adds any folder (resolved, so one folder is one
  Project) but Banda's own and those in them, which the engine names
  (`KernelBuilder::own`, #2273), `projects.browse` lists folders as a path is typed,
  `projects.update` renames, pins or archives, or keeps the Project's
  words to its Agents (`instructions` in its manifest, not its summary, up
  to `WORDS_MOST` characters, none in No Project; `ModuleProject::instructions`,
  and `projects.instructions` for a window; ADR 0165; those a Project came
  with from a file, or from outside the network, wait apart, as
  `instructions_waiting`, till `projects.trust` or `projects.restore` says
  the `instructions` its Person was shown, or a Person writes them, `project/came.rs`), and `projects.remove` forgets
  a Project: its modules stop what runs there (`Module::closing`), its data
  becomes `<id>.gone` and is deleted, and its folder is not touched. Data
  that cannot move, as on Windows while a file in it is open, is deleted
  where it is as the Project closes; a file that lands under the same ID
  waits a few seconds for the removal to end, then is refused (#5205). Each
  change is said in this machine's log (ADR 0127): after a command of
  `projects.*`, the kernel writes one fact `changed` as `projects`, a name
  no module takes, for each Project whose line in the list reads
  otherwise than the log last said, its subject the Project's ID and its
  payload which Project and what happened to it, `added`, `updated`,
  `located` or `removed` (`ProjectChanged`); a sign found as the engine
  starts is said so too. Alongside the sign, the folder adapter can
  supply a common source key for grouping in the list. It lives in
  memory alone and gives no access to another Project. The adapter's
  `source_files` name the local inputs. An open Project watches them
  through the shared watcher and publishes a changed key through the
  same log. A move or rediscovery replaces its watch. A command that
  changes nothing, or is sent again, says nothing. `projects.listed` gives the list with its place in
  that log, `at`, and who follows the Projects reads it again on each
  fact after it: every list of them in a window does (`useProjects`,
  `client/ui/src/hooks/use-projects.ts`), each machine's from its own
  engine, so a Project added by `banda project add`, by an Agent or from
  another window shows at once, and nothing is read again as a window
  comes to the front. What an engine finds as it starts, as a folder gone
  while it was stopped, no fact says: a window reads the list again when
  its engine says a new boot. A kernel with no module of the machine's
  has no log, and says none. A
  Thread in No Project has a Project of its own, `scratch` in `project.json`
  (ADR 0046): `projects.create { scratch: true }` makes it, with no name, in
  a new folder `~/Banda/scratch/<date>-<id8>/`, and `projects.update
  { scratch: false, name }` makes a Project of it.
- **A Project's file** (ADR 0184, `backup.rs`): its backup and its move.
  `Kernel::pack` writes a tar stream compressed with zstd: `manifest.json`
  first (`Contents`: the format, when, which Banda, the host key, the
  Project's id, name, epoch and log head), its `project.json`, its store
  by SQLite's online backup on a connection of its own, one moment's,
  copied in memory so no copy is left on disk, with what its outbox had
  not run abandoned and not yet settled: as the file's Project opens,
  its outbox's recovery has each effect's module hear it, once (#3555);
  where the file was restored and not moved, each module it holds
  anything of hears that
  first, as an effect `project.restored`, and so is at rest (#4767). The
  landing abandons what the file's outbox has too, and puts the rows of
  its store in tables this engine's own steps make
  (`store/remade.rs`), so nothing its schema says of the kernel's or of a
  module's here runs; those of a module not here come as they are. It
  refuses a file that holds what those have no place for, or that a
  newer version of a module here wrote;
  and the rest of its data folder but its lock, what
  is written half there and what a module keeps for its machine alone,
  as its `app.toml` says in `stays`. What a module keeps of the
  Project outside its data, as Codex's session journals, it copies for the
  file into a folder of the backup's own, as the kernel has it run an effect
  `project.packs` no module queued (`backup/packing.rs`, #4467). The stream is sealed by the
  `Sealer` port the engine gives (`Kernel::builder(..).sealer(..)`): the
  network module's, which seals with age to the keys of the Person whose
  file it is, as its log says, and names the host key. The kernel names
  no cipher and no key; with no sealer, no file is made.
  `Kernel::unpack` opens a file `by` an `Opening`, the recovery phrase
  or the file's own key a device unwrapped, text the kernel only passes
  to the sealer, and places one whole or not at all, at a folder of this
  machine, under its id where no Project here has it, or as a copy with a
  new one, trusted only as the Person says there and with no Copies; it
  lands only files and folders inside the Project's data, and refuses a
  newer format. It stays aside, as `projects/<id>.new`, till its log, its
  folder and its id are there, and is renamed into place last
  (`project::Aside`, #4828), once its store opened here and it and the
  Project's folder are on the disk (`Aside::landed`, #4847; Windows
  waits for no disk there yet). Where the engine ends in it, the next start
  takes it away and leaves what came into the folder. The older copy it
  replaces goes only then, so a start may find both, of one id: their
  logs say which is the older, and that one goes (`handed::replaced`). One in
  place that does not open all the same stays, listed closed with its why;
  with no older copy it replaced, it goes again. `projects.backup {project, to}` writes the file on this
  machine, its folder made where it is not, beside it until it is whole and on the disk
  (`host::NewFile`) and never over a file there, for a Person the
  machine lets manage Projects (`Manage`), the owner alone while a
  member's keys wait (#3049); `projects.sealed_to {from}` says the
  keys a file's key is wrapped to, which a device's page unwraps
  (`client/web/src/devices/seal.ts`); `projects.peek {from, phrase |
  key}` opens it as a restore would and reads its first two entries alone:
  its Project's name, when it was made, a folder under the root free
  for it, and `here`, its Project on this machine, which the file did not
  go on from: where their epochs leave that open it reads the file's log
  too, written aside for as long (`peek.rs`); `projects.restore {from,
  phrase | key, folder, copy?, trusted?, instructions?}` lands it, by one of them, as `projects.add` adds a
  Project, its Agents seeing no other Project's Panes till its Person lets
  them again (`sees_others`; a Person's move of a trusted one keeps it).
  A move from outside the network lands so too, and not trusted.
  What stays out of a file does not land from one either, by its name in any
  case of letters. Neither is an Agent's: a file carries the
  whole conversation past its wall. Its folder goes as `folder.bundle`, which the `Copier`
  port writes and reads (`bundle`, `unbundle`; git's, `apps/git`): every
  ref, and the work not committed, new and ignored files as a snapshot
  commit, the folder left as it was, and each Copy's branch, `HEAD` and
  work so; what stays out (an ignored folder, a file too big, a
  submodule, LFS, a Copy whose folder is not there) is said in
  `projects.backup`'s answer, with the file's `size`. Each backup bundles in a folder of its own
  in the data's `bundling/`, gone as it ends; one an engine that died
  left goes as the next starts. A restore makes the folder it names, empty or not made yet, and
  takes it away again where the file does not land whole; then each
  Copy in this machine's Copies' folder (`unbundle_copy`), where one not
  made never fails it and its Task's next turn makes it again. The format is
  2 since a file holds its folder. A Project handed to another machine
  (`Kernel::hand_off`, `kernel/src/handed.rs`) says so as the last event
  of its log, `project.handed_off {to, name, epoch}`; from then on its
  store refuses every module's write in words ("This Project moved to
  devbox"), again as the engine starts, until `take_back`, and its
  outbox takes no effect to run; it is refused while an effect runs, and
  to the machine itself. Its file is made only of a log so fenced, sealed
  to the target machine alone (`SealedFor::Machine`), opened there by
  `Opening::Machine`, lands only on the machine it names, and writes
  `project.arrived` there. A Person's own backup of it lands anywhere and
  takes it back at the next epoch, as `take_back` does
  (`project.taken_back {epoch + 1}`), so a copy of the move is the older
  wherever the two meet. Either is written into the landed log before the
  Project opens. A file of a Project already here meets it by lineage
  (`handed::meets`, #3064): refused where it is the older (its last
  handing event is in the log here, or it has none); it takes the copy's
  place, under the Project's own id, where that copy was handed on by a
  move the file's log holds (refused where its Copies or another Banda
  would lose it, as `projects.remove` is); else the two changed apart.
  A Person's file, or a move's from outside the network, is then refused
  and writes nothing here: who made it is not known. One of a machine of
  the network fences the copy here by `project.doubled {to, name, epoch}`,
  naming that machine by the key it proved at the door ("…changed here
  and on devbox since a move: keep one copy"), a fence up already
  staying: `projects.keep_here` keeps it, removing it keeps the other.
  The same method lifts the fence of a Project handed to a machine that
  never answers (#3578): an admin's and a Person's alone, it asks the
  other machine nothing, says first what follows and the move's epoch
  (`check`), and by that epoch takes the Project back as `take_back`
  does, refused while that very move runs. A move's
  source asks its target `projects.landed {project, epoch, event}`
  (`Administer`): true where the log here holds that very move, by its
  `project.handed_off`'s ID (by its epoch alone where an older engine asks
  or is asked), no answer where the Project is here and did not open. Not yet: the move that
  carries it (`projects.move`, step 4b), a Copy's folder, a folder that
  is no repository, the window's screens that restore a file (step 5),
  and a team member's file (#2949, #3049, #3064).
- **Trust** (ADR 0083, decision 5). A Project is trusted or not, `trusted`
  in its summary; its `project.json` says `untrusted` only when it is not,
  so one that does not say is trusted. Only the Person changes it,
  `projects.trust { project, trusted }` (the right `Trust`), which refuses
  an Agent's pass, in a trusted Project too, and
  tells the Project's modules (`Module::trust_changed`); an Agent reads it
  in `projects.list`. Like every right, it is kept at Banda's API: what an
  Agent's shell runs runs as the Person until the fence (ADR 0083,
  decision 1). The scratch Project of a Thread in No Project is always
  trusted. A new Project is trusted as `projects.add`, `projects.create`
  or `banda project add --trusted` says; when they do not, it is trusted
  unless its folder looks foreign, and a folder the call made looks so
  only by the repository it is in. The window's Add Project asks
  `projects.foreign` of a folder on disk first, there or to be made: one
  that looks foreign asks the Person, in the Banda menu, "Not yet"
  (Enter) or "Trust", and the answer is the call's `trusted`; another, or
  one that already is a Project, says nothing of its trust. A folder that
  already is a Project keeps its own trust, unless the call says. A
  Project not trusted wears a grey dashed circle at its sign's corner, and
  the Person trusts it later from its menu in the sidebar or its
  settings, on a card that lists what will load. Whether the Person said
  they trust it is `trust_said`: in the trust step as they added it, by
  `projects.add` or `projects.create` with `trusted: true`, or by
  `projects.trust`; its `project.json` keeps who said it and when
  (`said`). The first engine with the fence said it once, as the upgrade,
  of every Project trusted then but a scratch one, by the manifest's
  `version` (`old::said_before_fence`; ADR 0083, F0-3), and keeps in its
  data folder that it did (`said-before-fence.json`): no later start says
  it of any. Only a Project whose trust was said gives its Harnesses the
  Person's GitHub token and SSH agent.
  `projects.foreign { folder }` says whether a folder looks foreign and
  why, and which Project it already is, for Add Project to ask (ADR 0084,
  decision 13); a folder not made yet is looked at as it will be. It
  looks foreign when its repository was cloned from a network, or has a
  remote on GitHub of another account than the one `gh` is signed in to,
  or the folder, or one above it up to its repository's top, holds
  `.claude/`, `.codex/`, `.mcp.json`, `.devcontainer/` or
  `.devcontainer.json`. The look reads only regular
  files of the repository, a bounded start of each: its config and HEAD's
  log. It runs no git, and asks `gh` only its account, offline.
- **Event log.** Append-only, with typed events, one per Project. Windows and
  the CLI subscribe to it. A subscription sends only what its view needs.
  The database itself refuses to change or delete an event.
- **Durable listeners** (ADR 0082, decision 6; A5 of the architecture
  vision). A module hears a log only through a `Listener` it names
  (`ModuleProject::listen`, `listen_to_machine`), one name to one
  listener, and the kernel keeps how far each has heard in
  `kernel_cursors`, beside that log, so a restart resumes there and loses
  no fact. `Listener::late` identifies matching facts waiting at startup,
  after the saved cursor through the head the listener found. This also
  works on a fact read from history during recovery (#4397).
  Its own facts a module hears as it likes; another part's only
  through a listener its `app.toml` declares, with the part and the kinds
  (`[needs.listens.<name>]`, `ModuleProject::hears`), and the kernel
  refuses one it does not declare, so who hears whom is read in the
  manifests (ADR 0082, decisions 2 and 5). One listener names no part: it
  says `published = true` and hears what the Apps installed from a folder
  publish, each fact only while its App is on in that Project and
  publishes it at the version it was written with, which the kernel reads
  as it gives it (ADR 0217). `ModuleProject::published` names those facts;
  a part of the build publishes none so, and the machine's log is not
  heard so. After a restart it may be given a fact written before its App
  published it, as its cursor moves only with a fact it is given: one who
  minds keeps where it began to hear, as a wait's `place` does. And one
  method asks an App by a name it is given: `ModuleProject::ask_app`, a
  `call` method of an App installed from a folder that runs in the
  Project, for an Agent, whose right is judged each time as the router
  judges its own call (ADR 0226). Only `agents` uses it, for a Task that
  waits on a change in what an App answers. Reading
  the log is not held so yet (#1928). Of the machine's log, one who only
  reads is told what its `app.toml` gives readers: facts by their kinds,
  or by the field that names the reader's device (`[readers]`), and with
  no such table none.
  A fact that names a Person in the field an `app.toml`'s `[own]` says is
  that Person's own, in any log: a follower is told theirs alone, by any
  name of theirs, whatever their role, and an Agent its Person's while no
  one else wrote in its Task (`Told::is_told`, `Members::is_own`). A
  module's own listeners in the engine hear all.
  A listener new to a log starts at its head. In one scope
  `Listener::react` commits the reaction and its cursor together. A
  duplicate is refused. Across scopes `Listener::once` keeps the
  reaction under the receipt of `CommandId::derive(listener, event)`,
  then advances the cursor. If that last write fails, it retries only
  that write and preserves the reaction's result.
  For both, a database or I/O error holds the next fact behind the
  failed operation (#4012). The delay doubles from one second to at
  most thirty, letting the Project close meanwhile. `Listener::prepare`
  gives a repeatable local read the same treatment outside the writer.
  A cancellation or other failure ends that listener until it is opened
  again. Only the module can intentionally do nothing for a fact.
  Work outside the store (git's checkpoints) or spanning several facts
  (pulls' shell calls) acks separately after the work is done
  (`Listener::ack_through`). It can run again after a crash, so it
  looks before it acts. An effect that waits for the
  reactions (`ModuleProject::reacted`) waits for every listener of its
  log. A Project's cursors in the machine's log go as it is removed, and
  its listeners end as it closes: what a module keeps of a Project past
  one call holds it weakly (`ModuleProject::downgrade`).
- **Access decision.** One function decides whether a Participant may perform
  an action on a target, and one caller asks it: `access::Members::allows`,
  which finds where the caller stands (`Standing`: their role on this
  machine, and whether the Project is trusted; ADR 0179). Every method and
  every subscription passes through it, before any module code runs. A
  role says what a Person may do (ADR 0179, decision 3): an admin
  everything, a member all but administer the machine, a viewer read; a
  Person with no role, nothing. An Agent works for one Person at a time
  (#5369): the one whose turn runs or ran last, else who began its subject.
  It has rights while they have a role, and no more than the lowest among
  the Persons its subject is for: them, who began it, and each other who
  wrote to it (#3374). One who was removed counts there by the role they
  last had, a member's at most, and one not known here who wrote or began it as a
  member once somebody was removed, as it may be them; so no removal raises
  an Agent, nor takes the rights of a turn that is another's. One more who may
  have written, whom nothing says any more (`lost`), counts so too wherever
  there is or was another member, and on a machine of one is that one. Between the
  owner's machines it is stricter: a Task one who is no member there wrote in
  reaches none of them, nor does one that such a one may have written in. A word that waited, as for a machine
  that was away, is judged by whose it is in place of whose turn runs. The
  kernel asks the port `Starters` at the hello of the Agent's pass and
  before each of its calls and streams is decided, and keeps the answer in
  `Members`: whose turn it is by the latest read, and who wrote added to
  what it learned before in the run, so what they allow only falls. Access
  fails closed: where that read fails or comes late, the call is refused as
  `busy`, to be tried again, on a machine that has or had another member,
  whose turn it may be; nothing is kept of it and nothing is said. A
  Person removed takes the rights of what works for them with them at once.
  Where the standing fell, it tells the port, and the module says so, unless
  the last line it said of it was the same. The agents module answers from
  its own rows (`author`, then `parent`, up the chain, the authors of
  messages and who answered Questions; ADR 0179, decision 21), and the
  engine wires it as it wires `Copier`.
  An Agent whose Person is not known stands as the owner while the owner
  is the machine's one member, and as a member once it has more (#2813).
  One whose pass names no Task, as the one a Harness process's shells
  share, only reads once the machine has another member, no Person's own
  though, and for good: nothing says for whom a shell works. Banda's own
  tools carry the session's pass, which names its Task, and go on changing
  what it may; what a session is given no tool for, such an Agent asks its
  Person for. An Agent reads and changes the work,
  changes the Project itself (`Manage`) where its Person trusts the Project
  its pass keeps it in (ADR 0162): a Project's modules and `projects.*`, never the
  machine's or the window's. It never says what is trusted (`Trust`, nor
  `trusted: true` in `projects.create` or `add`: a Project it makes is not
  trusted), nor what its Project's Agents see (`sees_others`), and its pass
  names no other Project, by ID or by folder, until ADR 0162's step 2. It
  never decides what an Agent asked a Person, nor runs programs as the
  Person (`Run`: a terminal, git's acts with their hooks, the browser's
  setup), which it runs through its Harness. It administers the machine
  (`Administer`: its members, the invitations that bring a Person, its Harnesses'
  accounts and keys, its own files, its updates; ADR 0179, decisions 14
  and 21) only as an admin's Agent, in a Project they trust, and only
  through what its tools reach; who is a member, a Person alone changes.
  A read can need `Administer` too. The refusal for an admin's Agent in a
  Project the admin does not trust covers both reads and writes (#3235).
  The machine's own network, its machines and the owner's devices, is
  the owner's alone to change, as the network module holds it. A method that needs more for some of
  what it is given asks `Call::allowed`, as `settings.set` does for the
  machine's own files. No file outside `access.rs` asks for the owner but
  those `kernel/tests/architecture.rs` lists, a list that only falls.
- **Members** (ADR 0179, decisions 1 and 19). The kernel's own
  `members.*` lists this machine's members (`Read`): each by the name
  their invitation gave, who brought them and since when, as their first
  fact says, the owner marked `owner`, and
  the caller's own entry `you`. It gives one another
  role and takes one out (`Administer`), but for the owner, who stays
  its admin (ADR 0179, decision 22); an admin names themselves
  (`members.name`, decision 23), and a
  Person comes in by an admin's invitation with a role, as their device
  comes in at the door (`Members::admit`, the same write under the same
  lock). Each change is a fact
  `changed` as `members` in this machine's log, the log of its scope and
  not the Person's network log (ADR 0164), so the members are this
  machine's alone: its subject the Person's ID, its payload the Person and
  their role, or none once out, the name an invitation gave, and the root
  of the network that brought them where their own Banda's did: the host
  key that signed its first entry (`NewMember::root`, #2771). No one
  comes in by that ID with another root, once they are out too, until an
  admin frees it (`members.free`, #5175), a fact of its own, `freed`: the
  next who comes in by it binds theirs. The door's port is told the first
  root until then (`Devices::members`), so freeing alone opens nothing.
  `members.known` says what the machine knows an ID by: the name it last
  had, never who holds it now. A fact
  from before names neither, and an engine from before reads one that does
  as the member it was. Its author is who changed it. The kernel reads
  them through as it opens the machine's scope; a log that says none has
  the owner as its one member, an admin, and says so first. An engine before this one passes over facts it does not know.
  A machine that joined the Person's network keeps the PersonId it
  minted, its owner, and `Members` keeps decision 8's table of names:
  the network's Person, and the ID they go by on each machine of it, as
  the log this machine keeps itself says them
  (`Devices::whose_network`), are other names of the owner. The engine
  hands over those it starts with (`KernelBuilder::also_named`), so a
  module that opens knows them (#5272), and the door takes each change.
  So the Agents of a Project another of their machines began stand as
  theirs once it is moved here (#5215), and a module asks of a Person
  its rows name with `ModuleProject::known`, which says whether they are
  the owner, and whether they are a member now. `Members::named` is the
  one place that says whom a name names, and `role_of` and a module's
  `Call::person` read a Person through it; the door tells the devices'
  port every name of a member and whom it names (`Devices::members`). A
  member's own ID is always theirs, a former member's too but the
  network's own, only the owner has other names, and nothing on disk is
  rewritten (decision 19).
  What is a Person's own, as their Quiet (ADR 0181, decision 5), a
  module asks of `Call::own(right)` (`Members::own_to`): a Person's, by that
  name; an Agent's Person's, the Person it stands as as `allows` reads
  it, decided at that right: it reads its own anywhere, and changes it
  (`Manage`) only where its Person trusts its Project, and above `Read`
  only where its subject is that Person's alone: one another wrote to is
  refused, and so is one whose last read of who wrote failed, as `busy`,
  until a read ends well;
  an Agent whose Person is not known stands as the owner while the owner
  is the one member, and is refused once there are more (#2813).
  What is the owner's alone, as their look and their keys, a module asks
  of `Call::as_owner(right)` (`Members::as_owner`): refused unless
  `own_to` says the owner, by any name of theirs, so an admin is refused
  it as a member is, and so is a machine that brings a Task. It is the
  one door a module has to "is this the owner?": none compares a Person
  with the owner itself (the architecture's `kernel-owner-asked`).
- **The Project wall** (ADR 0019, decision 2). A caller with an Agent's
  pass calls, subscribes and streams only in that pass's Project. The
  kernel checks it where it finds the Project, before the access decision
  (`access::within`), for the API and for callers in the engine alike. A
  call that names no Project runs in the pass's; any other Project is
  refused. `projects.list` shows it only its own. Its one way past it is
  `Call::other`, in a method that needs `Manage`, which it calls where
  its Person trusts its Project: it writes in the other Project by its
  Person's role (`access::reaches_others`; ADR 0162, decisions 7 and 8).
- **What only main calls.** A `methods!` line marked `here` is called
  only by a program on this machine, as the window's main hands the seed
  of its device key (`network.dial`): its dispatch asks
  `Call::asked_here`, which refuses a device at the door, a pass and an
  Agent, whatever the line's right; such a line is no tool, and no pass
  or guest reaches it. It does not hold against a page served with the
  owner's secret on the loopback, where the engine serves no door: that
  page comes as a program on this machine does.
- **A command carried to another Project** (ADR 0166, decision 6). A
  module's own code carries one of its commands to the same module in
  another Project of this machine (`ModuleProject::deliver`), for the
  author it names: only to a method the module says takes it
  (`Module::arrives` says `Arrives::FromProjects`), under a receipt there, so carried again it arrives
  once, by the author's rights there with no trust, walled in that
  Project, and the handler reads where it came from
  (`Call::delivered_from`). It is the wall's one door for an Agent's
  words, and the module's rules decide what it takes. One the engine found
  as it started and has not opened yet refuses for now, not as one that is
  not here, which is final (`reach_carried`, #4952); so does any Project
  not of this machine until the engine gave its road to the others, which
  it does once all are open (`Peers::road_comes`). A call that reads
  goes by `ModuleProject::read_everywhere`, the same way with no receipt
  (decision 4), to every other open Project of this machine
  (`ModuleProject::neighbours` names them) and, for an Agent, of the
  Person's other machines. It waits for this machine's first opening of
  its Projects to end, a second at most (`Peers::whole`), so with the reads
  after it a read stays within what another machine waits (`GATHERING`), and
  `ReadEverywhere::unanswered` names the Projects here that gave no
  answer, each a null: one that refused or was late, one whose folder is
  missing, and one the opening had not tried yet when that second ran
  out (#3186). A
  Project handed on to another machine is neither read nor a neighbour
  here: its new host answers for it. An Agent's call that reads one other Project at
  length, as a file's pieces, goes by `ModuleProject::ask`, the same way
  with no receipt, so what it answers is kept nowhere there. It only
  reads: a call that needs more than `Read` is refused on both ends
  (`peers::reads_only`; ADR 0166, decision 6, amended 2026-12-11).
- **A command another machine brings** (ADR 0166, decision 6; ADR 0164,
  decision 6, amended). A machine of the Person's network, come to the
  door by its host key (`devices::Guest::network`), brings a command a
  Project of its delivers to a Project of this one: the call's frame
  says `carried`, the Project it comes from and the Agent that wrote
  (`access::Carried`). `Kernel::carried` runs it by the way above, as
  that Agent's and never the Person's, and the handler reads the machine
  too (`Call::delivered_from_machine`), which the kernel says by the key
  that opened the session, not by what was sent. A paired device and a
  machine expected for a move bring none, and a machine of the network
  reaches nothing else of a Project (`tests/door.rs`). A machine
  expected for a move stands as the Person who expected it, and never
  above a member: the router refuses it what needs `Administer`; a
  machine of the network stands as the owner.
- **A machine's own word** (ADR 0182). A `carried` with no Agent is
  what the machine says in its own name. It stands as
  `Participant::Machine`, named by the key that opened the session, and
  runs only a method its module marks `Arrives::FromMachines`, which no
  Agent's word runs: the mark is its whole right, and the access rule
  gives a machine no role, no trust and no Person (`access::arrives`;
  `tests/door.rs`). `ModuleProject::deliver` takes one with
  `Participant::Machine` for the author and carries it only to another
  machine.
- **The road to another machine** (ADR 0166, decision 6). A Project
  this machine does not have is one of another machine of the Person's
  network: `ModuleProject::deliver` gives an Agent's command for it to
  the port the engine fills (`Machines`, `Kernel::reaches`), which
  brings it to that machine's door, where it arrives as above. A module
  says only the Project: where it lives is not its to know. The engine
  brings it to every other machine at once, and the one that has the
  Project answers; no machine keeps where a Project lives.
  `ModuleProject::read_everywhere` reads every Project of the other
  machines the same way (`Machines::gather`): a carried call that names
  no Project and no command, which each machine answers for all of its
  Projects of the Person (`Kernel::carried_read`). What it read is by
  machine (`Gathered`), so one that gave nothing is named, not taken for
  one with nothing to give; `ModuleProject::ask`
  goes as a command does, with no command, and the machine that has
  the Project answers that call alone. A Person's word goes
  to no other machine, and with no road there is no such Project; before
  the engine gave its road, as it starts, the machine is only away.
  All three leave by one place, `ModuleProject::road_for`. The other
  machines are the owner's. An Agent that works for the
  owner in a Task they began, and no other member wrote in, goes as the
  owner's (`Members::crosses`). Any
  other names the Persons its Task is for, by the names the network
  knows them by (`Carried::persons`, `Members::persons_of`; ADR 0166,
  decision 6, amended 2026-12-22), and the machine it reaches judges
  them by its own members (`Members::judge`, in `Kernel::carried_arrival`):
  refused where one of them is no member there, or one by another root
  (each is named with the root of the network that brought them, none
  for an ID a machine made, and the roots must match, or be none on both
  sides; #2771), it stands as the lowest
  of them and never above an Agent whose Person is not known there
  (ADR 0179, decision 10). The machine that names them is trusted for
  whom it leaves out: its key speaks for the owner's own already. Such
  a word needs protocol 2 (`devices::NAMES_PERSONS`), and one that names a
  root protocol 3 (`devices::ROOTS`): on the wire a Person with no root is
  a bare ID, as protocol 2 reads it (`access::Named`). The port is told
  so (`Carried::speaks`, the `speaks` of `Machines::bring` and
  `gather`), asks no machine that speaks less, and refuses with words
  that name it where no other has the Project; a read hears it gave
  none. A command run before and brought again still gets its answer
  (`Arrival::judged`). Whom the Agent acts for it asks the port
  `Starters` itself, by the Agent (`acts_for` with no subject), as an
  effect goes with no call before it. An Agent that works for one
  not known is refused in words, or told in `ReadEverywhere::elsewhere`
  that no other machine was asked. What a module sends of its own as
  news of what one there asked for goes whoever's Task it is
  (`Arrives::NewsFromProjects`), naming none to judge: so to a Banda
  that judges no Persons too. The owner's own word and news say who began
  the Task (`Carried::began`, #5302): a machine of more members then reads
  their own for the Agent (`Call::own`), whose rights stay as they
  were, and an older Banda passes over it. The read of whom to wake names
  a member who began the Task to judge too, so one that names no Persons
  is not asked it. Between two Projects of one machine all of it holds the
  same (#5429): both ways ask `ModuleProject::news_of` who began the Task,
  whoever's turn the Agent works on (`tests/deliver.rs`).
- **This machine** (ADR 0025, decision 1). A module whose data holds
  every Project's, as the workspaces do, is the machine's
  (`Module::scope`). The kernel keeps one more store like a Project's for
  those modules, in the engine's state folder (`machine/`), with its own
  receipts, event log and outbox; a Project's modules never open there, nor
  the machine's in a Project. Their methods name no Project. The machine is
  no Project in `projects.list`; `welcome` names its ID, which a window
  follows and streams by. An Agent's pass stops at it, but for the
  methods marked `tool` (ADR 0032): the kernel hands each call the pass's
  wall (`Call::wall`: its Project, and whether that Project's `sees_others`
  is on), and the module answers with what the wall shows. The
  workspaces' tools show an Agent its Project's Panes, the others' outline
  when let, and let it open, move and close only its Project's Panes of
  the kinds that run nothing as the Person, given only the args that
  choose what each shows (ADR 0083, decision 3), moving and closing only
  the ones it opened (`Pane.by`).
- **Tables by prefix** (ADR 0062, decision 5; A4 of the architecture
  vision). A module's tables and indexes go by its name and `_`
  (`notes_items`), and a SQLite authorizer on each store's writer and
  reader holds its SQL to them (`kernel/src/tables.rs`): in its
  transactions, its reads and views, and its migrations, which open no
  store once one reaches past. The kernel's own tables, `kernel_*`, a
  module reaches only through the kernel's API (`Tx::say`,
  `Tx::enqueue`, the log's reads); all the kernel's SQL in a `Tx` goes
  through `Tx::kernel`. A module's SQL reads and writes its own tables
  and reads `json_each`; only its migration steps make tables and
  indexes and change columns, and each foreign key they leave must point
  at its own tables, which the kernel reads after each step. The rest is
  refused until a module needs it: a transaction or a savepoint, another
  database, a pragma, a view, a trigger, a temporary or virtual table,
  dropping a table (its data is kept, ADR 0085), and renaming one, as
  SQLite does not tell the new name (a module rebuilds a table under a
  new name it owns). A module whose id changed keeps its tables' names,
  for data at rest is never renamed: its `app.toml` declares the
  prefixes it kept, `legacy-prefixes`, which its engine part tells the
  kernel (`Module::legacy_prefixes`), and the kernel refuses one that is
  another module's name or reserved (`kernel`, `sqlite`, `pragma`,
  `json`) (ADR 0085, decision 12). It declares the ids it had too,
  `was`, the oldest first (`Module::was`): its methods answer by one
  (`agents.send` as `threads.send`), and what a log holds under one is
  read under its name, a filter by either hearing both. What the kernel
  keeps for it at rest (its ledger of migrations, its listeners'
  cursors, its effects, its commands' receipts) stays under the oldest
  id, so a build from before the change opens the same data; only its
  new events carry the new name. A method that moved to another module
  answers by its old name too: the new module's `app.toml` declares the
  start of the old names, `was-methods` (`Module::was_methods`), as the
  settings module's `keys.settings_` answers `keys.settings_set` by its
  `set`. Entering a module empties its
  connection's statement cache, so it is never handed a statement
  decided for someone else, and both connections run with
  `trusted_schema = OFF`. What a module's SQL reaches past is refused as
  it is prepared, logged with the module and the table, and reaches its
  caller as `internal`.
- **Identity.** A port: it says which Participant a connection's token names.
  On one computer, whoever holds the engine's secret is the owner. Later it
  is OIDC, or our accounts.
- **Devices** (ADR 0124). A port beside Identity, for the door: this
  machine's host key and the devices it paired, which the engine keeps
  and hands to the door's router (`kernel/src/devices.rs`,
  `devices::router`). The door is a second way in beside the API, over
  the same session, for the Person's devices on any pipe; the API stays
  for the programs on this machine, with the owner's secret and their
  passes, and the door takes neither. Both ends prove a key on every
  connection:
  - the door speaks first, a `challenge` with a nonce, the host key, the
    time and the protocols it speaks, signed by the host key;
  - the device answers `hello` with the range of protocols it speaks, its
    ID, a nonce of its own, and its key's signature over the door's
    nonce, the host key, the origin its page came from and its own
    nonce, so it opens no other connection, no other machine, and no
    page elsewhere uses it;
  - the door answers `welcome` with the protocol it picked and, as
    `door`, the host key, the device and the host key's signature over
    the device's nonce, which no pipe that repeats an old challenge can
    make; or `goodbye`: `forbidden`, and to a device that proved itself,
    `revoked` once this machine removed it, or `protocol`. An ID it never
    paired whose `hello` a key it removed signed is told `revoked` too:
    the port names those keys, the latest first, and at most
    `REMOVED_TRIED` are tried, before anyone is known. A `goodbye`
    to a `hello`, and the one that ends a session, is signed by the host
    key over that `hello` as the door heard it and the reason: a client
    marks it `signed`, the machine's own word to what it sent, and acts
    on no other.

  Before a key is proved the door holds two bounds, by every road
  (#3376, `kernel/src/devices/bounds.rs`). Both of the engine's door
  listeners, its TCP port and the pipes a road hands it, are `Pipes`,
  which says what it knows of a connection as its connect info
  (`devices::Knock`).
  - **Bytes.** From its WebSocket upgrade until `admit` welcomes it, a
    connection may send 64 KiB (`FIRST_MOST`): its `hello` or `ask`, and
    the pings that keep an asking connection alive. Past that it ends.
    One the port asks for its own network, as it proved an invitation
    that brings a member and said it brings one, may send 1 MiB more
    (`NETWORK_MOST`), in one `network` frame within the time of a first
    frame; what does not come so reaches the port as none (#2771,
    `kernel/src/devices/asking.rs`).
    The upgrade's own head is bounded by the HTTP server's buffer, and
    the door's other routes, a page's files and an upload, by nothing of
    the door's. Once welcomed, the session's own bounds hold, and a frame
    takes up to 32 MiB for a window before P4-2.
  - **Count.** The sessions that wait unproved have rooms, and a full one
    keeps out none of another's. A road says which key brought a pipe and
    the Person whose device that is: each Person has a room of their own,
    256 places (`PERSON_MOST`), 128 a key (`PAIRED_MOST`). Keys this
    machine has not paired share one of 128 (`UNPROVED_MOST`), 2 a key
    (`STRANGER_MOST`). The TCP door names no key, so what comes there
    shares one more of 128: it listens on loopback, for this machine's own
    window and what `tailscale serve` brings.
  - One more gets a `goodbye` `busy`, "try again in a moment". A place is
    given back however its session ends: welcomed, refused, out of time to
    say its `hello` or to read what the door says, hung up; and as the
    engine takes its asking, as it then waits there, which has bounds of
    its own. A client takes a `busy` before the challenge, signed by no
    key, as a connection lost, and comes again.

  A device's session acts as the Person who paired it, and a module reads
  the device as `Call::device`. Removing a device ends its sessions at
  once, each told `revoked`: the port says each removal
  (`Devices::removals`), and a session asks whether its own is still
  paired. The door tells the port when it refuses a proved hello from a
  removed device (`Devices::refused_revoked`), even under an unknown ID.
  A device the port says now stands under another id
  (`Devices::stands_for`, as where two machines' logs met) is no removed
  one: its `hello` by the id it knows goes on as the device under its id
  now, the `welcome` proving the id it said, and a session by the old id
  ends with no `goodbye`, as a lost one, so it comes again (#4698). Taking a member out (`members.remove`) ends their devices'
  sessions at once too, with every stream and subscription in them, and
  those of the machines they expected, whatever the port does: a session
  asks the rule of its `hello` (`kernel/src/devices/standing.rs`) each
  time the devices or the members change (#3401).
  The door also serves the window's page to a browser that asks for
  one, from the page's build beside the engine's program
  (`engine/src/page.rs`; SE5): itself only, by a policy that lets it load
  nothing from elsewhere, and never on the API's port.
  A device this machine has not paired asks at the door with `ask`, by
  its own key, and waits there under a code both screens show; the
  network module keeps the askings in memory, and `network.allow` or
  `banda devices allow <code>` pairs one (decision 6).
  One that holds an invitation the Person made there (`network.invite`,
  ADR 0152, decision 3) says its proof in the `ask`, an HMAC under the
  invitation's secret over the door's nonce and its own key, and is
  paired with no one asked. One an admin made with a role brings a
  Person new to this machine (ADR 0179, decision 15): the engine makes
  their ID and answers the door with them (`devices::Came`), and the door
  takes them in as a member, by that admin, before it says `paired`
  (`Members::admit`); a member it cannot take in lets in no device. A
  device's session acts as the Person its record names, and a device
  whose Person is no member is let in no more.
  The door is served on each pipe the engine has, not only its loopback
  port: `devices::pipes` is the port that yields the others, byte
  streams that name no transport, as a stream of a device that dialled
  the machine's host key (ADR 0177, decision 2).
  The contract's client speaks both ways in (`sdk/contract/src/engine.ts`,
  `door.ts`): its `Address` says the owner's secret, for the API, or a
  `DoorKey`, for the door: the device, the host key it paired with, and
  what signs for the device, which never hands the client its key. At the
  door it answers only a challenge that host key signed, takes what the
  door says one frame at a time until the `welcome` proved the key over
  its own nonce, and says a door that is another machine's as a refusal.
  Either way it sends what it follows and hears right after its `hello`,
  before the `welcome`, so a connection costs one round trip less.
- **Copies** (ADR 0145, decisions 7 and 8; `copies.rs`). A Project keeps
  its Copies in its `project.json`: folders made from its own, each for
  one Task to work in apart, in `<root>/copies/<folder's name>-<8 of the
  Project's ID>/<name>`, beside the scratch Projects' and never inside a
  Project's folder. `projects.copy` makes one, `projects.copies` lists
  them, `projects.copy_lost` says what removing one would lose, and
  `projects.uncopy` removes one, refused while that loses work that is
  nowhere else unless `all` is said. `projects.may_copy` asks the
  Copier whether the folder can be copied at all (`Copier::takes`), for
  a new Task's start to say before anyone asks for one: its `invalid` is
  the reason, and a failure to ask says none. A call or a stream may name a Copy
  of its Project, by its name, beside the Project (`copy` in its frame;
  `Kernel::answer_in`, `stream_in`): its module then sees the Copy's
  folder as the Project's (`ModuleProject::folder`; `own_folder` is the
  Project's own, `copy` the Copy), so every module's method acts in a
  Copy with no parameter of its own. The Project is the same in all
  else: its data, its log, its trust. What makes and removes a Copy is
  a port, `Copier`, as the Environment is: the kernel knows no git, and
  the engine gives it git's worktree. With none, no Project has a Copy.
  A Project says whether what starts in it starts in a Copy
  (`starts_in_copy` in its manifest and its summary, set by
  `projects.update`, only the Person's; `ModuleProject::starts_in_copy`):
  the module that starts work reads it, as agents does for a new Task.
  A module makes and removes them through its Project
  (`ModuleProject::make_copy`, `copy_lost`, `remove_copy`), and has one
  whose folder is gone made again from its branch (`copy_again`,
  `Copier::again`), under the same one-at-a-time as making. A pass
  reads and changes only its own Project's. `projects.copy` and
  `projects.uncopy` run as they arrive, outside their session's queue,
  as a checkout may take minutes; each Project does one at a time. A
  Project that has Copies is not removed, as only its manifest names
  their folders: `projects.remove` says to remove them first. A method
  of the kernel's own or of the window's takes no Copy: one list,
  `NO_COPY` (`router.rs`), refuses a Copy named for one, and the CLI,
  for the Copy of its folder, and the window's `Engine.in` read it. A session's pass
  asked of a Project seen in a Copy (`in_copy(name)?.pass(…)`) names
  that Copy (`router.rs`, `seen`): a call under it that names none acts
  there, so a session's tools need no word of it, and it names no other
  Copy, as the Project wall holds an Agent in its Project's folder, this
  holds one in its Copy's. A pass that names none, as the one a Harness's
  process hands its shells, or a Task's in the Project's folder, may
  name any Copy of its Project. A module of the machine is seen in no
  Project's Copy: it takes a pass that names one, a path its Agent names
  there starts at its Copy's folder and is held in it
  (`Reach::of_machine`), and it reads which Copy that is
  (`Call::works_in`). For a pass that names none, that is the Copy its
  call names, where its Project has one of that name, as a Harness's
  shells name the Copy they run in; a name its Project has not changes
  nothing, as a window's Pane in a Copy names it in all it asks. A Copy
  removed under a session refuses that session's calls, which say so.
  Not yet: reading the Project's own folder from a Copy through Banda,
  which the ADR allows; and a fact that says a Project's Copies
  changed.
- **Environment** (ADR 0084, decision 1). A port beside Identity: where a
  Project's programs run. A module starts each through its Project's
  (`ModuleProject::environment`), never itself: a `Program` (its
  arguments, never a shell line; what it adds to and takes from the
  environment it starts in; its folder, `cwd`) on pipes (`spawn`), where
  it leads a process group of its own and is killed once let go of, or on
  a terminal (`pty`), where it leads a session of its own. Either hands
  back the kernel's `Started`, the handle that asks it and what it started
  to stop and kills them (ADR 0090, decision 3): TERM and KILL to its
  group on Unix, with HUP first on a terminal, and there to all in its
  session, which a holder may wait to be empty (#464), each process
  known by its number and start (`processes`, which the engine's
  `children.rs` stops a crashed run's leftovers through too); on Windows, where each is
  born in a Job Object that none of it may leave, both end the Job
  Object, and a Harness's adapter is asked by its stdin closing. On
  Windows `local` starts only a program it found itself, on the host's
  PATH as it is now (below), so Windows' own search never reaches
  `WindowsApps`. A terminal comes back as the port's own `Pty`: what the
  program prints, what is typed, its size and what runs in front. What
  tells a program which Banda it is in is the kernel's too
  (`host::inside`, `BANDA_VARIABLE`; ADR 0141, decision 4): that Banda's
  folder first on its PATH and its program in `BANDA_BIN`, which the
  engine's adapter gives each program it starts, so no App does. A module signals none of the programs it started: the git
  module's bookkeeping git starts as a `Started` too. The engine gives
  the kernel its adapter: `local`, the platform's `banda-environments`,
  which runs the program on the host as Banda always has; a kernel given
  none starts nothing. Harness processes, terminals and the git acts the
  Person asks for start there, and with them all they start: an Agent's
  tools, the MCP servers its Harness runs, dev servers. What keeps
  Banda's books (git's status, diffs, checkpoints and watch through
  `banda-git-cli`, Files' reads) runs on the host and
  executes nothing of a Project's. The machine's scope has the same
  environment, for the Harness process its `harnesses` module asks and
  Codex's app-server that reads its limits. A `Program` says whose it is
  (`Whose`, ADR 0083, decision 1), and only the constructor of whose it is
  makes one, so it has holes in the fence (`Holes`) exactly when it is one
  to start behind it. A Harness's process (`harness`) and its CLI asked
  about itself (`harness_probe`) are ones to start behind the fence: a
  Project's Harness process with the holes its Project has, such as its
  Claude Code sessions and the files it keeps for messages, and in its
  folder once the Person trusts it; the machine's and a probe with none. A
  terminal the Person opened (`terminal`) and a git act they asked for
  (`act`) are the Person's own, outside it. `local` reads whose a program is
  to start it where it belongs: a terminal's only on a terminal, and one to
  fence never on one. Where the machine has no terminal, as Windows yet, a
  terminal's program becomes an act on pipes (`on_pipes`), as a Harness's
  sign-in does; no other program changes whose it is.
- **The fence** (ADR 0083, decision 1). `platform/fence` on Linux: the
  engine is its own launcher, `banda fence`, which an environment starts
  from the engine's running program (`/proc/self/exe`) with the program
  after `--` and what to do, a `Spec`, on a sealed memfd only that child
  keeps; it refuses a spec another build wrote, and refuses to run as
  root. On its one thread, before anything else in the engine runs, it
  closes what its starter left open, lets go of the starter's terminal,
  makes a user, a mount and an IPC namespace (the user mapped to itself),
  keeps `/sys` read-only and gives the program a `/dev` of the fence's own
  (the devices a program needs, its own terminals and shared memory), pins
  every folder above what it covers that the user may rename, covers each
  folder the spec hides with an empty one of its own and puts back the
  holes in it, keeps the read-only folders so, sets `no_new_privs` and
  Landlock's scopes where the kernel has them (scopes only, so the
  sandboxes Harnesses make inside still work), and then starts the program
  in a PID namespace whose first process mounts its own `/proc`, reaps and
  passes signals on, each signal reaching the program once. It writes
  nothing on stdout, exits as the program did (a signal `n` as `128 + n`),
  takes the fenced tree along when its starter goes, however it went
  (it watches the starter's process, not the thread that started it), and
  stops with `125` before running anything when a step fails. With
  `--status-fd` it says how the start went on a pipe of its own, which
  closes as the program runs, so a program that is not there is an error
  of the spawn, not an exit. `banda fence --probe` does
  all of it for real over Banda's own folders (every Banda's state and data
  hidden, every Banda's config read-only, the session's runtime folder
  hidden; a folder reached through a link the user could move refused),
  checks from inside what it covered, and prints one JSON line: `holds`
  with its layers, or `missing` and why (`no_user_namespaces`, `refused`
  by the system, `setup_failed`). The crate makes no process of its own:
  `platform/environments` stays the one place that does.
  `banda serve` builds the base and probes it once
  (`engine/src/fence.rs`), and its `local` environment is
  `Local::fenced`: a Harness's programs start through `banda fence` with
  the base and their holes, the Person's terminals and acts as they are;
  where the probe found no fence, every program starts as `local` starts
  it. The base hides the session's runtime folder, and the other
  sessions' and the container and machine managers' sockets where they
  are. The SSH agents are no part of the base (`fence::ssh_agents`,
  `SshAgents`): a program whose `Holes` say `ssh_agent` reaches the one
  `SSH_AUTH_SOCK` names, through a hole where it is the user's socket in
  a hidden folder, reached through no link the user could move, and as it
  is where it is in sight, and keeps the variable then. Any other loses
  `SSH_AUTH_SOCK`, and starts with every agent's socket in sight hidden:
  that one, those the Person's ssh config names as `IdentityAgent`, the
  well-known agents' (1Password's folder, Bitwarden's, GnuPG's), and
  ssh-agent's folders (`/tmp/ssh-*`). A program behind the fence gets no `BANDA_STATE`,
  `BANDA_DATA`, `BANDA_ROOT` or `BANDA_CACHE`; a Harness's gets `GH_TOKEN`
  and the SSH agent only in a Project the Person said they trust
  (`trust_said`, `Place::said` in `Harness::launch`), and no GitHub token or
  `SSH_AUTH_SOCK` in any other, fence or none (`Credentials`, which make
  no other process).
  The kernel holds what the probe found (`Fence`): `welcome` carries it,
  `banda status` prints it, and the agents module starts a new Thread in
  Full access only where it holds whole, with Landlock and no `docker`
  group (`full_access.rs`); elsewhere Supervised. A Thread's Full access
  is marked as chosen where the fence held or not, and a turn of one the
  fence does not keep now runs Supervised and says why in
  `thread.configured` (`supervised`). Full access in `agents.toml`'s
  `start.<id>.mode` counts only as the Person chose it in Settings →
  Agents, which writes the file through the engine (`settings.set`),
  where the engine keeps their choice in its state (`modes-chosen.json`,
  `chosen_modes.rs`); found only in the file, it is no one's, and a new
  Thread starts as the fence has it. A host whose Harness's process has
  something an Agent ran listening under it is not let go for idling. Until
  the fence is designed whole it is off, for every build, and
  `BANDA_FENCE=on` turns it on (ADR 0115). An Agent's `banda settings` and `banda keys bind` go
  through the engine (`settings.set`, `settings.reset`,
  `settings.rename`), which refuses under a pass what only the Person
  changes (`Settings::only_the_person`, and what each file says of its
  own keys, `SettingsFile::only_the_person`).
- **Passes** (ADR 0083, decision 2). A module asks its `ModuleProject` for
  a new pass of an Agent (`pass(agent, thread)`), 32 random bytes in hex;
  the agents module asks as a session opens, naming the session's Thread,
  and for each Harness process's shells, naming none. The kernel keeps
  passes in the host's own store, `passes.sqlite3` in the engine's state,
  until the Host scope has its store: hashed, so the store holds no pass,
  each with its Agent, its Project, its Thread, its audience (`ws`, the
  API, today) and when it expires. What a module gets is a `Pass` its
  session holds: dropped, as the session ends, it is revoked. The agents
  module's process holds a session's pass while the session is open in
  it, and the module holds each process's pass while its Project is
  open. A pass a session holds is renewed an hour ahead every quarter of
  an hour; one no session of this run holds, as one of the run before,
  lasts until the hour its last holder gave it ends, and a use does not
  renew it. As the engine stops it revokes none, and gives every pass
  its sessions hold a whole hour, so a restart keeps the passes of the
  sessions that go on. A Project removed takes its passes with it. A
  store that does not open is put aside, and a new one made. A `hello`
  with a pass connects as that Agent, in that Project, and a module
  reads the pass's Thread as `Call::thread`: the module that asked for
  the pass named it, never the Agent.
- **Module registry and API.** The registry routes commands to their
  module, delivers events to subscribers, and serves the API. `welcome`
  lists the engine's modules, so a window shows only what the engine has,
  and names the engine's boot, which another start changes: a window
  that hears a new one knows every session of the last ended. It lists
  the engine's Apps too, `apps`, each with its version and the major of
  the App API it is written to, as their manifests say, and the apps
  module's `apps.describe` gives each App's methods (ADR 0082, decisions
  2 and 14); `banda status` prints the list. The protocols the kernel
  speaks are `devices::PROTOCOLS`, oldest and newest, which the contract
  takes from its generated files (`PROTOCOL_RANGE`). A `hello`, the API's
  and the door's, says its range, version and build, and every end picks
  by one rule, `devices::pick`: the newest both speak, or a refusal that
  names both ranges and which Banda to update (ADR 0183, decision 1).
  `max` rises when a frame on the wire, or a method, field or meaning a
  client of the range uses, is taken away or changed (a new method or
  optional field moves nothing), and `min` only past the last Stable's
  `max`, which `ci` holds: `scripts/contract.mjs --stable` refuses a
  break of that Stable's contract until `min` rose past it (decisions 6
  and 7). It is `[1, 3]`: 2 since a carried word names the Persons its
  Task is for (`devices::NAMES_PERSONS`), which a machine that speaks 1
  would read as no one's; 3 since it names their roots
  (`devices::ROOTS`), which one that speaks 2 would not compare. At 4
  the door asks a member's device for its own network (#2771): built, and
  off while `max` is below it.
- **Streams.** A module can answer a window with live pieces that are not
  facts, such as what a terminal prints: the window asks for a stream
  (`stream`) and hears its pieces (`piece`) until it ends (`ended`) or the
  window lets it go (`unsubscribe`). The access decision runs when it
  starts, and again as the machine's members change (`Held` in
  `access/held.rs`): one its Person's lowered role may hear no more ends
  with that refusal, as if they had let it go, and the session goes on. One
  asked with `again` and refused `forbidden` is kept by its session
  (`once_let` in `api/hearing.rs`), among the streams it may hold: once
  its caller's role changed so that they may hear it (`Stands` in
  `access/held.rs`), it is opened by the same decision and answered a
  second time, `ok`. An Agent's is not kept, as its next turn may be
  another Person's. The client asks so for each stream that only watches,
  and asks again at once for one cut as it was heard, so it goes on from
  there; one that acts is never asked again.
  Each stream has one piece on its way at a time, so a window that reads
  slowly holds the module back, which sends more in the next piece.
  One an Agent opened, a subscription too, is of the Person whose turn it
  was opened in (`gates.rs`). Before a change of the module that answers
  `Starters` is committed, the store closes the gate of each stream whose
  Task the change says a fact about, and nothing passes a closed gate: the
  session asks it as the socket takes a frame. Once that is committed, the
  gate's own task reads whose turn it is: the same Person's, who still may, opens it, and
  what waited goes on in its order; another's ends it `forbidden`, one that
  cannot be read `busy`. The write is answered once that was read, so a turn
  starts after what the one before it opened was judged. What an
  Agent opens is answered once that was first read. As its Project closes, a
  subscription still says `resync` once it is open again. A change rolled
  back reads the same, and opens it. A machine that never had another member
  closes none.
  Nothing of a stream is logged; a window that connects again asks again
  and hears it from the start.
- **The window's road** (ADR 0029, decision 2, amended 2026-12-14). Some
  work is a window's, such as its pages. A module's method asks a window
  that can do what it needs (`Call::ask_window` with a `Can`: `act` for
  the Person, or `browser` for a tab of Banda's browser) and awaits the
  answer, within a time it gives. A window hears every module's requests
  on one stream that names no Project, `window.requests {can}`, and
  answers each by `window.answer`; it says by `window.touched` that its
  Person touched it. All need the right to run as the Person, so no
  Agent holds, answers or touches them. Many windows hold the road at
  once, one for each session; a session that takes it again ends its
  own earlier hold. A window is its Person's, by the name the machine
  knows them by, and a request goes only to a window of the Person its
  caller stands as (`Members::own`: an Agent's, the Person who started
  its Task; refused where that is not known on a machine of more than
  one member), never another member's (#3375). Among theirs it goes to
  the window touched last of those that can, else to the newest that
  can, and to that one only; only that window, in its session, answers
  it:
  one that stops hearing refuses what it was asked, which may have run,
  and no other is asked in its place. `touched` marks only the session
  that calls it (`window::SESSION`, which the API's session sets around
  each call), at the engine's time, in memory. A window from before says
  no `can` and is taken as both, and never touches. One that lets a
  request go unanswered within its time (the `within` its asker gave)
  loses its touch, as one whose connection went dead unseen: the request
  itself still ends as `may_have_run` and is never asked of another
  window, and the next request goes to another. With no window that
  can, or none that answers in time, the ask is refused, and says what is
  missing or whether the work may have run. Each request carries that
  time, and the window stops its handler past it, so what the handler
  holds goes.
- **An action runs from anywhere** (ADR 0127, decision 2). `banda act ID`
  and an Agent's `act` tool run any action of the window or of an App by
  its id, as its key does. Both call `keys.act` (`platform/keys/engine`),
  which checks the id and the args against what the manifests declare, as
  a line of `keys.toml` is checked, and refuses an Agent what acts as the
  Person (`runsAsPerson`, ADR 0083, decision 3) and what a field's scope
  does, as the Composer's Send; every other action is an Agent's to run.
  An action that declares no args is given none. It asks the window by the road, and main hands the
  action to its page and awaits the page's answer
  (`client/desktop/src/acts.ts`, the one road by which main asks the page
  to run an action; its menu bar goes by it too). The page runs it where
  the Person is now and says it ran, or why not
  (`client/web/src/window/asked.ts`): it has no such action, the focus is
  not in the action's scope, or the router did not run it there.
- **Receipts and outbox.** These carry every command along one path (below).

## Its files

One line for each module of `kernel/src/`, `lib.rs` aside: what it holds.
A module's own files are named on its line. A new module gets its line
in the same PR, and `kernel/tests/architecture.rs` checks that it has one.

| File | What it holds |
| --- | --- |
| `access.rs` | The one place that decides whether a Participant may do something, by the right a method names |
| `api.rs` | The engine's API: JSON frames over one WebSocket, `hello` and identity, and a file's bytes served by token; `api/frames.rs`, what the engine says, `api/origin.rs`, where a connection may come from, and `api/hearing.rs`, what a session hears |
| `apps.rs` | The Apps this engine runs, as the engine's scan of their manifests found them |
| `backup.rs` | A Project's file: its backup and its move, one sealed tar stream (ADR 0184); `backup/said.rs` reads what one says it holds |
| `copies.rs` | A Project's Copies, folders for a Task to work in apart (ADR 0145) |
| `cursors.rs` | How the log is heard: in order, with no gap or repeat, by a subscription or a durable listener |
| `devices.rs` | The door: where the Person's devices come in by their own keys (ADR 0124) |
| `environment.rs` | The environment port: where a Project's programs run (ADR 0084) |
| `error.rs` | A failure inside the engine, apart from a refusal of the call |
| `events.rs` | A Project's event log: facts appended, never rewritten |
| `export.rs` | An App's export: its events and tables as lines (ADR 0085, decision 10) |
| `fence.rs` | Whether the fence around a Harness's programs holds where they run (ADR 0083) |
| `foreign.rs` | Whether a folder looks like code the Person did not write, which decides a new Project's trust |
| `gates.rs` | Whether what an Agent hears may still go out: closed before a change of whose turn it is, opened by a read of it |
| `handed.rs` | A Project handed to another machine, as its log says it (ADR 0184, decision 7) |
| `hands.rs` | What the Person has in hand on this host: open terminals, running commands, the last key |
| `held.rs` | What waits for an older machine, held until it is newer (ADR 0183, decision 5) |
| `ids.rs` | Who acts: the IDs every part says, from `banda-base` |
| `kernel.rs` | The kernel: this machine's Projects and the modules that serve them |
| `listens.rs` | What a module hears of another, and one who only reads of the machine's log, as the manifests declare (ADR 0082, decision 2) |
| `members.rs` | The kernel's `members.*`: who is a member of this machine and as what (ADR 0179) |
| `methods.rs` | A module's methods, declared once by `methods!` (ADR 0014), and its facts by `facts!`: each kind with its version and payload, written by the declaration and listed in the contract's `Facts.ts` (ADR 0082, decision 2) |
| `module.rs` | The `Module` trait, through which alone the kernel knows a module; its scope and streams |
| `moves.rs` | A Project's move to another machine, both ends: `projects.move_to` here, the pieces (kept by `banda_system::host::pieces`) and landing there, which only a guest expected for the Project's move reaches (`access::GuestFor::Project`, or `ProjectFromOutside`; ADR 0184, decision 7) |
| `named.rs` | What a host is called and drawn by, the same in every window (ADR 0095) |
| `old.rs` | What older engines kept, moved once to where this one keeps it |
| `outbox.rs` | Side effects, run from the outbox in order, never from a live subscription; `outbox/carried.rs` has each module hear what a Project's file abandoned of them, once, as its Project opens (#3555) |
| `passes.rs` | An Agent's pass: its Project, its Thread and when it ends |
| `peek.rs` | What a Project's file says before it lands: the keys it is sealed to, and its Project's name, a free folder and whether it is here (`projects.peek`) |
| `peers.rs` | The road to the Person's other machines, for what a module carries there (ADR 0166) |
| `project.rs` | A Project: its folder, its data in the engine's, and what is delivered to it (`project/modules.rs` for running modules, delivery, reads and environment/window/outbox services; `project/log.rs` for the event log, listeners, reactions, tallies and store reads/writes). Its sign and source are found in its folder (`project/discovery.rs`). Data that came whole put in place once it opens here and is on the disk (`project/landed.rs`, `project/settled.rs`); opening its store, closing/drop cleanup and logging opens past `SLOW_OPEN` live in `project/opening.rs` ([the engine's page](../engine/README.md#what-it-does), #3528) |
| `projects.rs` | The kernel's `projects.*`: Projects added, made, trusted, changed, located, removed; `projects/trust.rs` says whether the Person trusts one, `projects/closed.rs` opens a closed one once it can, `projects/folders.rs` reads the folder a Person writes, `projects/signs.rs` discovers and picks a Project's sign, `projects/lifecycle.rs` lists, browses, locates and removes Projects |
| `pty.rs` | The terminal a program runs on, as the environment hands it back |
| `reach.rs` | The path guard: where a path really is, and whether its caller may reach it (ADR 0073) |
| `registry.rs` | What the apps module asks of the kernel for an App from outside the build |
| `router.rs` | The router: a call, command, stream or follow to its module, past the wall and the access decision; `router/follows.rs`, who follows a log and which of its events they are told |
| `running.rs` | What runs in a Project now: its modules, and the facts the installed Apps among them publish, changed at once |
| `scopes.rs` | The scopes: the machine's and each Project's, and where a module's method runs |
| `sign.rs` | A Project's sign: picked, found in its folder, or letters (ADR 0070) |
| `store.rs` | A Project's SQLite with one writer; `store/` holds command receipts (`store/receipts.rs`), schema migrations (`store/migrations.rs`), what runs once its connections close, the fence of a Project handed on, a module turned off in it, and the copy kept before an update's steps |
| `tables.rs` | Each module reaches only its own tables, by a SQLite authorizer |
| `window.rs` | The road from a module to the window, for the window's work (ADR 0029) |
| `working.rs` | How many Turns run on this host, so the engine keeps its machine awake (ADR 0097) |

The system layer under the kernel is a crate of its own, `banda-system`
in `kernel/system/` (#3391). A crate that uses it takes it itself, and
the kernel shows none of its names (#3553);
[its page](system/README.md) has its files.

`skill/` holds the kernel's topic of the Banda skill, `projects`;
`client/web/src/menu/menu.test.ts` holds that it names each of Add
Project's routes.

## The command path

```
command (with its ID)
  → the session's queue for its scope: it starts once the one before answered
  → receipt, begun: a resend gets the answer kept, or waits for the run
  → access decision (one exhaustive map: method → right)
  → module operation: rules decide, store writes
  → one transaction: the change · events · view tables · outbox rows · "written" on the receipt
  → receipt, answered: the value or a final refusal, and `at`
  → publish: one ordered lane per Project
  → outbox: side effects in order per target, run by the engine under this boot,
    or by a worker outside it under a lease; retried as their kind says
  → how one ended: one transaction with what its module writes of it, tried until it commits
```

- A session's commands to one scope, this machine's or a Project's,
  commit in the order sent (ADR 0082, decision 4): the API keeps one
  queue for each scope a connection sends commands to, and runs it one
  command at a time, so a client sends the next before the last answers.
  A module's calls that say so (`Module::in_order`) wait the same way in
  a queue of their own for each thing they act on, behind no command: a
  terminal's writes and sizes, so a key lands after the key before it,
  its Pane sends each as it is typed, its echo is one round trip away,
  and a program that reads nothing holds up no other terminal. The
  terminal's snapshot says so (`in_order`); for an engine that does not,
  the Pane sends one at a time (`apps/terminal/pane/src/input.ts`).
  Queues run beside each other, and other calls and streams wait in none,
  nor does a command its module says runs on past one write
  (`Module::runs_on`), as a sign-in that waits for the Person. A command
  still running after thirty seconds, which only one that hangs does,
  gives up its place, and the next starts beside it; the log says so. A
  session is one connection: order holds across a reconnect as the
  client sends its unanswered commands again, in order, first. One sent
  `once`, as a Person's mark (ADR 0096), is not sent again, so it keeps
  no place in that order.

- A session holds a bounded share of the engine (P2-4, #3269), each bound a
  const in `api.rs`. Past one, what comes is refused `busy`, which names
  the bound and its number, and nothing of it runs: the one code a caller
  may send again unchanged. Each bound is ten times or more the peak seen
  on 2026-12-13, on devbox, in a trial of `main` 8a986bac8: a window with
  324 Tasks in one Project, 12 working at once and open, and 36 Panes.

  | Per session | Peak seen | Bound |
  |---|---|---|
  | Calls not answered, queued ones too | 37 | 512 |
  | Subscriptions and streams | 122 | 2,048 |
  | Commands in one queue | 7 | 128 |
  | The largest message, and frame | – | 32 MiB |

  A message past the largest is not refused: its connection ends, as
  WebSocket's own limit does.

  The engine pings each session every 20 seconds, with WebSocket's own
  ping. A session whose hello said `pongs`, as the window's does, reads
  all along, so its WebSocket answers by itself. When one sends nothing
  for 60 seconds, not even that pong, its socket closes at once and its
  subscriptions stop: a phone gone with its connection half open frees
  what it held. A client that slept joins again as after any break, from
  its `after`. An engine's go as a device, as its hold of another
  machine, says `pongs` too (#3382). The CLI and an engine's other
  sessions read only while they wait for an answer, and say no `pongs`,
  nor does an older window: they end only as their connection does.

- An effect's end and what its module writes of it, such as how a turn
  ended, commit together. A write that fails is tried again; one that
  keeps failing settles the effect as failed, and a run that panics is
  failed too. So no effect stays running, holding its key, until a
  restart.

- Every fact and every receipt says where it came from (ADR 0190): a
  `Source`, which the kernel sets as it opens the change and no module
  names. A call's says `by: call`, the member it acts for (an Agent's,
  the member it stands as), the device, the API session, the pass's
  subject, the network's machine that brought it and its command; the
  engine's own change, an effect, a timer or its start, says `by:
  engine`, and so does what a Project picks up of the last boot as it
  opens, whoever's call opened it. A receipt names no command in its
  source: it is that command. The router sets it for all a call writes
  (`events::within`), and the store reads it as a change opens
  (`events::current`). A row from before has none, and keeps none. It
  is evidence: nothing decides a right by it.

- Every command keeps a receipt, whatever its handler does (ADR 0082,
  decision 4). The method's kind decides, not its right: a `call` keeps
  none, whatever it changes. `Kernel::answer` has the rule in full.
  - The receipt is written before the handler runs. A resend gets the
    answer it keeps and runs nothing again. A resend while the command
    runs waits, and gets what the run answers.
  - It names its author and keeps a hash of the params. The same command
    ID from someone else, for another method or with other params, is
    refused as `conflict`.
  - It keeps a value or a final refusal. A passing refusal, `internal` or
    `protocol`, is not kept, so a resend may go through, unless the
    command's change was written: then a resend gets `may_have_run`.
    A code of a newer Banda that this one does not know is read as
    `may_have_run` is, and keeps its word (`Code::Unknown`, #3588).
  - A run cut short, by a crash or by a caller that went away, gets no
    answer. A resend then gets `may_have_run`, and keeps getting it while
    the receipt is kept (below): the command never runs twice. So Files'
    writes and renames, which act on the disk before anything is written,
    are safe to resend.
  - The answer carries `at`, a seq of its scope's log: the last fact it
    wrote. A resend gets the same; a command that wrote no fact, as one
    that changed nothing, has none, so a client waits to hear nothing
    (#880); a refusal has none.
  - The writer syncs with `synchronous = NORMAL`, so receipts hold across
    a crash of the engine. A power cut may lose the last ones, and with
    them the `may_have_run` of a disk change made just before.
  - The kernel's own `projects.*` commands keep no receipt yet; they
    leave the kernel with A1 and A2 of the architecture vision.
- A side effect never starts from a live subscription.
- An effect holds its key while it runs, so its module bounds how long a run
  takes. A restart that cuts an effect short counts as a try. An effect
  that asks to retry waits longer after each try, for as long as its kind's
  `Retry` says (`Module::retry`): five tries by default, for work on the
  host; for work over the network, until a deadline after it was queued,
  then five tries more, so a host that slept through it still tries as it
  wakes. Runs cut short count up to five whatever the deadline. Then the
  effect fails and its module says so.
- An effect a machine of the network refused, its Banda older than the
  command (ADR 0183, decision 5), is held (`Outcome::Held`): what
  `ModuleProject::deliver` answers as `Undelivered::Held`, from the road's
  `NotBrought::Older`. It keeps its key, is due never and counts no try,
  by that machine's host key and the version it said. `Kernel::machine_said`,
  which the engine calls at each welcome of another machine, wakes it
  once that machine says another version: it runs again, its deadline
  counted from then, and is held again if refused so again. It survives a
  restart. `Kernel::others_are`, from the network's rounds, ends it as
  not delivered (`LEFT`) once its machine is in the network no more.
  It holds back no other effect of its key. A later one that must not go
  before it asks to wait behind it (`Outcome::Behind`): the kernel holds
  it as the nearest held one before it of its key is held, for that
  machine and version, in the statement that finds it, so it wakes with
  it, runs after it, and ends as not delivered with it. With none held
  before it, as one that woke while this ran, it is taken as a `Retry`:
  a try counted, so it neither spins nor waits for ever.
- A worker outside the engine runs the effects queued for one
  (`Tx::enqueue_for_worker`), under a lease (ADR 0082, A6): it takes one
  with `ModuleProject::lease`, keeps it with `renew` and settles it with
  `finish`. A lease runs on the engine's monotonic clock, never the wall
  clock. One that runs out is cut short at once, as a restart cuts the
  engine's own runs. A restart gives a lease a fresh term once: one its
  worker did not renew through a whole run of the engine is cut short as
  the next starts. Each time an effect is taken, its claim gets a new
  token, checked as the worker renews, as its module writes for it
  (`Tx::holds`) and as it settles: once the effect was taken again or
  settled, its late worker writes nothing. So an effect a worker runs may
  run twice, and its end is written once. The engine's own effects stay
  owned by its boot, which needs no clock.
- A receipt, and the row of an effect that settled, are kept 30 days,
  longer than the seven days within which a client sends a command again;
  then the Project's loop lets them go. A receipt's 30 days run from when
  it was last written, as its command began or was answered, so never
  from before its command first came: every resend finds it,
  `may_have_run` included. A receipt whose command still runs stays,
  however long. A command sent again within them gets its first answer;
  past them, it runs as a new one.
- Those seven days are a convention of Banda's clients for a command
  that carries no `not_after`: `banda mcp` sends a command again at once,
  within its session. A command may carry `not_after`, in ms since the
  epoch by the host's clock, as a message that waited for its machine
  does, seven days at most from when it was sent (ADR 0105). Its receipt
  is looked up first, so one that ran gets its answer however late. One
  not run yet is refused `expired` past it, before its module sees it,
  and `expired` is kept as its answer, so a resend gets it too
  (`Kernel::answer_in`; ADR 0082, decisions 4 and 16).
- Outbox rows are the kernel's bookkeeping, not records of the work. What a
  Person sees of an effect is the events its module writes.
- A window loads a snapshot at sequence N, then streams the events after N.
  It names the module, subject and kinds it shows, so it hears only those.
  The engine replays the log a page at a time, and a subscriber that falls
  behind catches up from the log. One that says `view` reads its snapshot
  again on `resync`: back with more than 5,000 events to hear, it is told
  `resync` rather than sent them, and follows on from the snapshot it
  read, so it is not told twice (#4826). One that says `passed` is told
  `passed { at }` as it catches up and then once each 1,000 events of the
  log, however few it hears: every event up to `at` it hears was said, so
  after a reconnect it follows on from there and not from its last event
  (#4865). One that decodes each frame strictly, as `banda follow`, does
  not ask and is told none.

## Checks

- **Architecture tests.** The kernel names no module, and the words of
  the product it says as it runs (Thread, Task, Copy, Harness, Pane,
  terminal…, by the parts of names and the words of strings) a list that
  only falls holds by file, `kernel-product-words` (ADR 0189, decision 7).
  No module reads
  another's tables, and a Pane imports only the API, `@banda/ui`, React and
  its icons, and the core only as `@banda/core/react`; what one imports
  beyond, as the terminal's Ghostty, a list that only falls holds, in one
  walk over every Pane (`client/ui/src/testing/panes.test.ts`). Beside
  the kernel's test (`kernel/tests/architecture.rs`),
  a list that only falls holds where the platform's Rust still names an App,
  by file and count; no App's names another, as what one hears of another
  its `app.toml` declares; and a second list, in `engine/src/apps.rs`,
  holds the App crates another crate still depends on (ADR 0062). The count reads names as written; a word
  that only looks like an App's, as the program `git`, is listed apart with
  its reason. No code of the engine starts a process but
  `banda-environments`, and the files named in its test, each with how many starts
  and why, that ask the host about itself or keep Banda's books and run
  nothing of a Project's (ADR 0084, decision 4); no code uses ACP's agent
  that starts its own. Each place that makes a `Program` is named there too,
  with whose it makes and why (ADR 0083, decision 1). A third list
  holds who still asks for the machine's owner, `owner()`, outside
  `access.rs`, where `Members` is the one caller of `decide` (ADR 0179,
  decision 20); `decide` is private there, so the compiler holds that it
  has no other.
  A fourth list holds where a handler still asks by hand whether its
  caller is an Agent: who may do what is its method's right alone (ADR
  0162, decision 8), and the list falls as each becomes one.
  Only the network module's engine crate depends on iroh, by any name
  (ADR 0177, decision 2), and on age (ADR 0184, decision 5). Inside it,
  only the relay's adapter (`dialled.rs`, `relayed.rs`) names iroh, and
  the engine implements none of its traits but the hello it lends
  (`banda_network::Hello`): two lists that only fall
  (`iroh-outside-adapter`, `network-traits-in-engine`; #3045).
  A pull request's or an issue's page is named only by `platform/forge`,
  which writes their one form: what names one elsewhere is a list that
  only falls (`forge-path-elsewhere`; #3484).
  A part writes a fact by its declaration (`facts!`), which says its kind,
  version and payload once and puts it in the contract's `Facts.ts`, and
  `Tx::say` writes what is `Declared`, naming no source: the kernel
  writes it on every fact (ADR 0190, decision 1). The kernel declares its
  own as a part does, the hand-over's too (`HandedFact`, as the `kernel`
  module), and writes none by a kind's string or declares one by hand
  (`kernel-emit-undeclared`, none). Where a part declares a fact by hand, as an installed App's
  events held to its `methods.json`, is a list that only falls
  (`emit-undeclared`, P4-4 of #2571); a test's fake part declares its own
  in its tests.
  Two more lists only fall (R4-02, R4-03): the crates the kernel and
  `kernel/base` build with (`kernel-dependencies`, here; the system
  layer's are `system-dependencies`, none of them Banda's), and the methods
  that act and are no command, so they have no command ID and leave no
  receipt (`acting-without-receipt`, in `engine/src/apps.rs`). Beside
  them there, the lines of the kernel, with `kernel/base` and
  `kernel/system`, and of
  `engine/src` without their tests each stand under a ceiling well above
  them (`kernel-lines`, `engine-lines`): a signal of growth and no budget
  a slice is pressed under, neither lowered to follow the lines nor
  raised but by Roma (2026-12-14). One more holds each kernel module's
  surface, the
  names it shows by `pub` (items, fields, re-exports), a module being a
  file of `kernel/src` or `kernel/base/src` with its children's folder
  (`kernel-pub-items`, #3168): a module grows deeper behind what it
  shows, and a split that shows more rises it. The system layer's
  modules have their own list (`system-pub-items`, #3391), and the crates
  that take the layer are a list that only falls (`system-takers`,
  #3553), none of them but the kernel naming its door,
  `banda_system::kernel`.
  Each check that reads Rust reads it without its tests by one cutter,
  `kernel/tests/cut/mod.rs`, which every crate's check takes in by
  `#[path]`: an item under `#[cfg(test)]` or `#[cfg(all(test, …))]` is cut
  to its end, and what follows it is kept.
- **The fence's tests** make real namespaces. Where the system refuses
  them, as devbox's CI containers do, each says why and skips;
  `scripts/check.sh` outside CI sets `BANDA_FENCE_TESTS=require`, so there
  that skip fails. CI's `fence` part, on GitHub's Ubuntu runner, sets
  `BANDA_FENCE_TESTS=all`: every test runs, and one that would skip for
  anything it lacks (namespaces, Landlock's scopes, bwrap) fails.

## Events, migrations and IDs

Events are facts with a version, and the log is never rewritten. Each module
keeps its own ledger of migrations. A module whose tables do not come up to
date in a Project (a step that fails, a step that reaches past its prefix,
or data a newer version of it wrote, but in a file that is restored, which
is refused) is turned off in that Project alone:
the Project opens, its other modules go on, the module's methods there
answer `app_unavailable` with why, and its effects wait as they are. A step
that failed left nothing, so the next start runs it again, put right or
not. The machine's own modules are not turned off: the engine starts with
all of them or does not start (ADR 0085, decision 8). Our IDs are UUIDv7, but those derived
from another, as UUIDv5: a command's ID from what sent it, and what a
workspaces command makes from its command's ID (ADR 0088, decision 11). A
Harness's IDs are stored as references.

### Going back a build

A step changes a store for good, and an older engine refuses a store a
newer one stepped. So before the first step of an update, a store's or one
of its modules', the kernel copies the whole store beside it:
`project.sqlite3.before-update` (`store/before.rs`, #3215). It is one copy
per store. While it copies a store and steps it, the kernel beats, inside
one long step too (SQLite's progress handler): `stepped_at` says when it
last did (#3373).
An engine started again over a step that failed keeps the copy
it had, while the store took no step of any ledger since; the next
update with a step writes over it. A backup leaves it out.

An engine that comes back from a newer build that did not start takes
the copy back itself (`KernelBuilder::back_from`, #3373). The engine says
so when an update's move went from its version and the build moved onto
never ran its two minutes (`guard::came_back`). Then, as each store
opens, where that store was stepped past what this build knows and its
copy was not, the kernel:

1. sets the store aside whole, by rename and with its `-wal` and `-shm`,
   as `project.sqlite3.from-<version>-<time>`. `<version>` is the newer
   build's, with nothing but ASCII letters, digits, `.`, `-` and `+`, and
   `<time>` is UTC as `20261214T101500Z`. This name is a contract: the
   updates module finds the files by it and names them to the Person;
2. renames the copy into the store's place, and opens it.

Nothing is deleted. A move that fails puts back those made before it, and
the store is refused with where it is; one a crash cut short is finished
as the store next opens, so no store opens empty in the place of one set
aside. Without both, a come-back and a store stepped past what this build
knows, a store a newer build stepped is refused, or opens with its newer
modules off, as before; so is one whose copy does not fit, refused in
words that name it.

To go back by hand:

1. Stop the engine.
2. For each store with a copy beside it, move the copy to the place of
   its `project.sqlite3`, and delete its `project.sqlite3-wal` and
   `project.sqlite3-shm`. The stores are each Project's,
   `projects/<id>/` in Banda's data folder, and the machine's own,
   `machine/` in its state folder (`~/.local/share/banda` and
   `~/.local/state/banda` on Linux, `banda-dev` for Banda Dev): an
   update that steps the kernel steps them all, and the older build
   refuses any one it left stepped.
   Moved, not copied: a copy left beside a store with its very steps
   passes for that store's way back at the next update.
3. Start the older build.

What was written since the update is lost. The copy holds what the store
held then, rows erased since too. Do not put back the copy of a Project
handed on to another machine: it has no fence, and the Project would be
on two machines. Steps an App takes while the engine runs (`Store::add`)
get no copy: an older App turns itself off in a store it does not know,
and does not shut the store. The copy is written whole under another name
and then put in place. No step runs until it is: a store whose copy could
not be made, or whose disk has no room for one, does not open, and says
why ("Banda did not update this store: …"), as a newer store does.

The IDs, the `id!` macro and a call's refusal (`Refusal`, `Code`) are
written in `kernel/base`, a crate of its own (`banda-base`), and
the kernel hands them on under its own name: an engine's crate takes them
from `banda-kernel`. Code that runs in a client too, the Tiling's model,
depends on that crate alone. Its feature `engine`, which the kernel turns
on, is what makes an ID text in SQLite and `new()` make one by the clock.
