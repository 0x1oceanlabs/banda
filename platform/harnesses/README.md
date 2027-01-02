# Harnesses

`platform/harnesses`: the machine's Harnesses, their Accounts and their
usage, and the code that speaks to a Harness.
[The architecture](../../docs/architecture.md#harnesses) is the map this
page is one part of. A change to this part changes this page in the same
PR.

## What it does

- **The machine's Harnesses** (ADR 0040): the ones this computer can
  start, and who is signed in to each, with no Project, so a Person signs in
  before making one. `harnesses.list`, `harnesses.account` (with the
  machine's log position it is current at), `harnesses.sign_in {harness,
  way}` and `harnesses.sign_out`. It owns `harnesses.toml`.
- **Discovery** (ADR 0203) checks for installed CLIs at startup and
  every 30 seconds. On a list using active built-ins, missing installed
  ones follow the explicit entries. Disabled entries, retirements and
  separate profiles win. On custom-only lists the Person adds built-ins
  by hand. `harnesses.accounts` offers missing entries in `available`
  to an admin, and per-machine help in `setup_notes` to all but viewers.
  The first Task and Arc use the same catalog as Settings. While no
  enabled Account is ready, each Agent has one row. Adding a missing
  built-in writes its entry on the Project machine and opens its setup
  sheet when the machine reports the entry. Only the next press starts
  installation. Check again reads the enabled entries, as focus does.
  Detecting the old `gemini` command alone never registers `agy`.
  Native CLIs keep their own sign-ins on each machine. Only the
  Claude Code and Codex integrations identify logins across machines.
- **What differs between Harnesses is one table** (ADR 0108, decision
  6): `platform/harnesses/engine/src/kinds.rs` has a row for Claude Code,
  Codex, Antigravity CLI (`agy acp`, with `agy usage --json` limits and
  `agy login --status` sign-in status), OpenCode (`opencode acp`) and Grok Build (`grok agent stdio`,
  device login, no limits reader). Grok reports its sign-in at startup.
  A status check replaces its idle account process so it sees a sign-in
  or sign-out in another terminal. An active login and Task processes
  stay in place (#5599). The row gives each Harness's
  home variable and default home, its CLI's variable (when an adapter runs
  it), its journals, how an API key account signs in, whether it signs in
  with a device code, whether a gateway asks for its key with a helper and
  how each reaches a gateway. Accounts, profiles, usage, limits and shadows
  ask `Kind::named` (by ID) or `Kind::of` and the row; what a launch does
  per Harness (Codex's shell variables, Claude Code's sessions folder) moves
  into one launch next.
  `tests/launch.txt` pins what each kind of entry starts as.
- **OpenCode** is a built-in on Linux, macOS and Windows. Setup installs
  its CLI (on Windows via npm) and leaves provider choice to OpenCode.
  Local models need no provider login. For a hosted model, run
  `opencode auth login` on that machine. Banda reads no provider keys
  or limits. Existing `opencode` entries keep their commands and enabled state.
- **Goose** runs `goose acp` from PATH or `~/.local/bin`. Setup installs
  the stable CLI without launching its interactive wizard. Before the
  first Task, run `goose configure` on that machine to select a provider
  and model. Setup checks the CLI installation only. Goose keeps the keys.
- **An account near its end is said once** (#3449, `limits.rs`): a read
  of the limits (ADR 0043) that finds a window at `[limits] warn` or over
  it says `limits.warned` on the machine's log, and keeps that it did.
  Each entry says its own; `LimitId` is the same from all that are signed
  in to one subscription. It is said by the reads there are.
- **Limits are joined by the subscription a sign-in names, never by an
  address** (ADR 0221): `Limits.subscription`, made from Claude Code's
  account and organization beside the token that asks (the account alone
  where no organization is there), or from Codex's
  workspace and address where its app-server says that same address.
  Antigravity says an address alone, so it has none. `shared` lists one
  subscription once, under its first entry, with the reading that worked
  last; the window's `onceOf` does the same over machines. One with none
  stands alone. A failed read keeps the windows there were only for the
  same subscription, and one read as another signed in is made again.
  For a new Task, `starts_on` applies the same limits to every entry in
  `Limits.also` and checks each sign-in separately.
- **An email known to be a different account's is not said** (#1202):
  `account` and `account_status` give who the Harness reports, with its
  address put right by the account its folder is signed in to
  (`sign_ins::put_right`). Claude Code keeps the address apart from the
  sign-in, with its account's ID: one of a different account goes with its
  organization, and `email_of_another` says so. With no ID to compare, it
  stays as the Harness said it.
- **What it writes is declared once** (#4313): `account_changed`,
  `list_changed`, `limits_changed`, `limits.warned` and `usage_changed`
  are `Fact` in `engine/src/module.rs`, which the contract's
  `harnesses/Fact.ts` is written from.
- **One who only reads, a viewer, is told an Account by its name**
  (#3418): `sign_ins`, `limits`, `list` and `accounts` answer them no
  address, no program's arguments and no other machine's logins, and
  start no read.
- **The limits are read with no window open too** (ADR 0043, decision 4,
  amended 2026-12-17): only for an entry whose Agents worked since its
  last read, said by a turn's `Harnesses::at_work`, at most each 15
  minutes, and after failures each 15, 30, then 60 minutes, saying
  nothing. A turn counts as work while it runs, a wait for the Person
  in it too.
  Claude Code's account of an API key is never read: it has no limits,
  whatever plan its folder is signed in to. Codex says itself whether it
  runs on a key.
- **A machine says what its Accounts are in one answer** (ADR 0108,
  decision 4): `harnesses.accounts` gives each entry, the Harnesses they
  are accounts of with their title and what a new one is called, and the
  default and the fallback, by the rule that an account that is off takes
  no role and the fallback is never the default. It follows the folders
  the list is made from and writes `harnesses.list_changed` each time the
  answer reads otherwise, whoever changed it: a command, `banda`, or a
  hand in the file. The window keeps one answer per engine
  (`useAccountList`), read again on that fact and kept as of while the
  machine is away; it works out none of it. A rename is a `list_changed`
  and never an `account_changed`, which ends processes.
- **Where a new Task starts is read with no program run**
  (`harnesses.starts_on`): from the limits as last read and each
  folder's sign-in. Antigravity's folder says nothing of it, so what
  `agy login --status` last said counts, for fifteen minutes and in
  memory (`src/accounts/answered.rs`, #4884): a read of its limits asks
  it too, and a sign-in or sign-out by Banda forgets it. Overlapping
  checks count in the order they started. A refusal of usage takes
  precedence over a login report, even a newer one (#5592). That it is not
  signed in counts as not known, as it may work by a key. While the
  default is out, the read has it asked behind it, and `list_changed`
  has the windows read again where the answer is another. Grok's is not
  known until its word was seen on a real sign-in (#2546), so a Task
  never moves to it by itself.
- **A turn refused for its usage limit puts its Account out** (#5566;
  `src/accounts/refused.rs`), and the entries the limits list with it as
  of one subscription, also while the limits are not known, which alone
  puts nothing out. The turn says so by what `Harnesses::at_work` gave it,
  and its limits are read within a minute. It ends as something that began
  after the refusal shows room, a turn that went through or a read; at the
  time its Harness said, or after fifteen minutes where it said none; and
  as the entry is signed in anew, by Banda, or by hand where its folder
  names whose sign-in it is, or has another key. What began under the
  sign-in before says nothing. An account on hold or with a billing issue
  has room in every window, so no read ends that refusal, only a turn that
  went through (#5570); the two kinds are kept apart, and neither ends the
  other. Which of the two it is, where its Harness said it, is
  `out.account` (#5574). Of Codex, a read shows room only where its app-server does not
  withhold `ordinaryUsageAllowed`. It is kept in memory alone, and a change of
  it is a `limits_changed`.
- **A limit of some models is not the account's** (#5570;
  `src/accounts/of_models.rs`): a spent window whose label names models
  (`Weekly · Fable`), and a turn refused for one, put an entry out only
  where its new Tasks start on one of them, and only room of theirs ends
  it, a turn on it or a read of their windows. The agents module gives
  what a new Task on an entry runs (`Harnesses::runs_from`): `agents.toml`'s
  `[start.<id>]` over what the entry last offered. The two are matched by
  whole words. Where the model is not known the limit counts, and so does
  a window whose models the entry offers none of. A model its Person
  picked for the Task goes before that, on every account of the Harness it
  was picked on (`starts_on`'s `picked`): those accounts come first then,
  the ones that offer it before the rest, and another Harness's only once
  none of them has room.
  While some of its models are out and others are not, `Limits.models`
  says of each an entry offers whether it is, and by which windows, so a
  Task's card may name its own limit and offer the others. A model of
  which that is not known is not in it, and none is where nothing was
  read or the last read failed.
- **A machine says its logins in the network's log and answers the
  others'** (ADR 0174; `src/accounts/network.rs`): as it starts, as the
  list or a sign-in changes and every five minutes, it reads who its
  folders are signed in as and says it there. `harnesses.accounts`
  answers in `elsewhere` the logins the network's other machines hold and
  this one does not, of a Harness it runs, with the machines that hold
  them, and writes `list_changed` as they change. In `machines` it says,
  for each Account with a plan's login, the other machines signed in as
  it and those that are not: Settings draws both, a line under an
  account's card and a card for each login elsewhere
  (`pane/src/accounts/Elsewhere.tsx`). A login has one name
  and icon on every machine that holds it, the last the Person gave it
  (decision 5): an entry keeps when it was named, `named_at`, which the
  one door that renames it writes, and an Account another machine named
  later takes that name, icon and time here.
- **An Account changes through one door, on its own machine** (ADR 0108).
  `harnesses.connect_account`, `update_account` (a name, an emblem, whether
  it is offered) and `set_start` (the default and the fallback) are
  commands: the window and `banda account` call them on the engine of the
  machine the Account belongs to. They and `set_models` ask `Administer`,
  as the machine's settings files do: an owner or an admin, and for the
  first two their Agent where they trust its Project (`set_models` takes
  no pass). What a Harness runs stays the Person's, written with
  `settings.set` on that engine. `update_account`, as `connect_account`,
  the sign-in's methods and `remove_account`, a member calls too, for an
  Account of their own (below).
- **A member's own Account runs their Tasks alone** (ADR 0179, decision
  18; P3-7 of #2567, #2950). Its entry in `harnesses.toml` names them,
  `person = "<PersonId>"`; an entry that names no one, as every entry
  before it, is the machine's, which every Person's Task runs on. A
  member who is no admin connects one with `connect_account`, which keeps
  it for them, in a folder Banda makes in `data/accounts/`: a folder
  already on the machine, or a login held elsewhere, is the admin's to
  connect. It is never the machine's default nor its fallback, named or
  as the first one on. A Task starts on it, moves to it (`agents.switch`,
  `go_on`, an Agent's asked move) and opens a turn on it only when the
  Task acts for that Person (`switching::serves` in the agents App); a
  removed one's Tasks move to the machine's default. A member signs in
  to theirs (`login_account`, `login_watch`, `login_input`,
  `login_status`, `login_cancel`, `login_finish`, `keep_login`,
  `sign_out`), reads who is signed in on its page (`account`, without
  the ways, whose programs hold the machine's environment), renames it,
  turns it off and removes it: the module's one guard, `yours`, lets an
  admin, and their Agent where they trust its Project, change any entry,
  and a member Person only the one kept for them. `accounts` tells each
  caller what is not theirs to change, and why (`refused`), and is said
  to read otherwise as a member's role changes: Settings offers none of
  it, and no login or built-in to add is told them (#5526). It says too
  whether they may add one of their own (`adds`), which **Add account**
  offers by a new sign-in alone (#5529). Theirs on is their
  choice: `starts_on`, asked by them or their Agent, answers the first of
  their own that is on, and while it is out or signed out the first of
  the rest of theirs, the machine's default and its fallback that has room
  (`starts::chain`); turned off or removed, they start where the machine
  does. Their sign-ins are bounded apart from the machine's: two
  running each, what ended of theirs going as another starts, so a
  member never holds the admin's back nor waits on what ended
  (`Logins::reserve`), and a window of theirs takes up one that runs
  (`account_status`'s `login`). Who an entry is kept for is one rule
  at the module's door, `theirs`: the member Person, never their Agent.
- **A gateway's key goes with its Account** (#3817;
  `src/accounts/secrets.rs`). It is in the machine's keyring, else in a
  file only its owner reads, and a keyring may keep a call waiting at its
  prompt past the engine's end. So a key to forget has a mark first, an
  empty file called after its Account in `keys-to-forget`: an Account's as
  it is removed, and a new one's until its entry stands. As the engine
  starts it goes through the marks it left and forgets the keys no
  Account in use has. The marks are in each engine's own state, as Banda
  and Banda Dev share the keys: neither judges what the other is at.
- **A Person keeps a GitHub token of their own** (ADR 0179, decisions 18
  and 21; #2950; `src/github.rs`), beside the one the machine's `gh` is signed in
  with: `github_keep`, `github_forget` and `github_kept` act on the
  caller's own, under their id in the same secrets, and take no Person.
  It is kept as typed, never a reference another program reads.
  It is the Person's to keep, and no Agent's: an Agent is refused, and no
  pass or tool reaches them. `github::credentials` is its one reader: work
  for that Person, in a Project said trusted, holds theirs, and all other
  work the machine's. One kept that cannot be read fails the turn, which
  says why. Each secret has a note beside it, with an ID of that
  keeping, so who keeps one is known with no keyring asked. A process holds one token
  (`src/hosts.rs`): each a Person keeps of their own has a process apart.
  One replaced reaches the next turn once the process has nothing to do
  and nothing it started listens. One let go of is given to no turn from
  then, and its process goes once it has nothing to do; one kept since is
  another, with a process of its own.
- **What is kept for a member goes as they are removed** (#4643;
  `src/accounts/gone.rs`). The module hears the members' fact, as its
  `app.toml` declares, and lets go at once of that Person's GitHub
  token, and of each account kept for them, on or off, by an effect of
  the kernel's outbox: removed as `remove_account` does, tried until it
  goes, and then signed out, tried for some minutes. So it goes on after
  a restart, and takes only what they had as they were removed, also
  where they are let in again meanwhile. Where the machine has no
  account of its own on, their Tasks wait for the one theirs was of. The
  owner, by any name of theirs, keeps all. A token goes out of use at
  once, and one a keyring does not give up is asked for again as the
  engine next starts. A turn that still runs on the account may fail by
  the sign-out. One in a folder Banda did not make, or that is another
  account's since, is left as it is, and a Harness that does not sign
  out from Banda keeps its sign-in in the account's folder. That folder
  stays, as any removed account's: its Tasks' sessions are read from it
  as they move. Banda and Banda Dev on one machine share the accounts
  and the tokens, but each has its members: a removal in either takes
  them from both.
- **The engine runs a sign-in to its end** (ADR 0108, decision 5): as it
  ends the engine lets go of the Harness's processes and writes
  `account_changed`, then says it is done. The window watches it on
  `harnesses.login_watch` and may close; `banda account login` is one
  process, stdin its input, stdout its events, the exit code its end. The
  polling calls stay as an Agent's commands, `banda account login-status`
  and the like, and no tools of `banda mcp` (`seldom`; ADR 0173,
  decision 4); `login_finish` only lets go of
  the report. A way that signs in with the Harness's own program runs it
  on a terminal, and on pipes where the machine has none, as Windows yet:
  Claude Code's and Codex's print their page and read a code so too.
- **`banda account`, `banda secret` and `banda harness` are filters** (ADR
  0108, decision 3): the result alone on stdout, a list one JSON object a line narrowed
  by flags, IDs on stdin for `-`, a refusal as JSON on stderr
  (`engine/src/account.rs`). An Agent reads how to use them in the Banda
  skill's topic `accounts`, `skill/accounts.md` here.
- **A Harness is set up in steps the engine runs** (ADR 0140): `setup
  {harness}` says its steps, Git, install, then sign in, each done, waiting,
  running, asking or failed; `setup_start` runs what is not done, in
  order, and answers at once; `setup_watch` is it as it changes and
  `setup_cancel` stops it. One per Harness at a time, with no call or
  window waiting (`engine/src/setup.rs`). `banda harness setup ID` is the
  same calls as one process: its steps and what they print on stdout,
  stdin's lines the sign-in's codes, 0 once a Thread can start on it. It
  is the Person's: an Agent's pass starts no setup. The install is its vendor's own
  installer, a line of `kinds.rs`'s row for this system, run on pipes for
  at most 30 minutes and watched as a sign-in is; the sign-in is the one
  above. Setup and `account_status` use the same choices for the
  account's kind. The paired window on the machine uses the plan's
  `own_way`. A different device can use only a way marked `anywhere`.
  For a Codex subscription this is the CLI's device code, even when the
  adapter lists only its browser login. A running `device_login` in
  `login_status` or `setup` asks the Person to enter the code on the
  provider page. Both views show the code immediately, or the CLI's
  instructions if the format is unfamiliar. Only a click opens the
  HTTPS page on this device. Setup clears the output when the device
  login ends. A missing way never switches
  the account from API billing to a plan. The CLI is found in its
  vendor's folder, which no PATH may
  name yet (`cli.rs`). A step is done when the
  engine finds it so: a `git` found, the CLI found, someone signed in. Git
  is the machine's and the one step that may ask the system for a right
  (winget, Apple's tools, `pkexec`); failed, it holds back no other. Its
  `ready` says a Thread can start on it: installed and signed in, Git
  aside. When an installed CLI fails to start or gives no sign-in
  report, `sign_in_unknown` is true and `ready` is false. Check again
  reads the status without starting an installer or a login. The Person
  can still try it for this Task. A slow or refused read leaves other
  setup rows available. A Harness Banda does not know has no steps and
  stays usable without a check.
- It asks through a Harness process of its own, with no session, in a
  pool keyed by the machine's ID, let go after five minutes with nothing
  asked.
- **A sign-in or sign-out writes `harnesses.account_changed`**, its
  subject the Harness's ID and nothing else. Every holder of that
  Harness's process lets go of it: this module, and each Project's agents
  module, which hears the machine's log (`ModuleProject::listen_to_machine`)
  and lets go of its own hosts of it without waiting. A host that was
  starting then is let go the next time it is asked for (`hosts.rs`
  marks it stale). The command answers once every reaction handled
  the event, so a call after it finds every old process gone.
- **The code that speaks to a Harness is the crate `banda-harnesses`**,
  which knows nothing of Threads: the list and its file, finding the
  Person's CLI, a process (`acp::Process`: starting, recording, agreeing
  on ACP, who is signed in) and the pool of processes. A process starts
  in the environment of the Project the pool is asked for, and ACP speaks
  on its pipes (`acp/pipes.rs`); a short run apart from a Thread runs in
  the Thread's process. That program is the entry's start: a carried
  Harness's is its adapter, on Node, which runs the CLI. The CLI is found
  on the host and asked its version in the environment, and with `local`
  all of it runs on the host. ADR 0084's split, the adapter on the host
  and its CLI in a box, found there, comes with the `container` adapter
  (its decision 5, plan step 3). The agents module wraps a process with
  its sessions' handlers and capabilities. The agents module and
  `harnesses` share one list. The version a CLI says is kept by its path
  as the latest look found it, by any process, and checked against its
  entry's `minimum` at each read: a Thread stops warning once the Person
  updated it and checked again.
- **A Task picks up a CLI update on its next turn.** Before reusing a
  process whose sessions can resume or load, the pool checks the CLI
  if its file changed in size or modification time, or a minute has passed
  since the last check (a launcher can stay the same). Only a different
  reported version replaces it; a failed check leaves it. A process with
  work in progress or a listening server is set aside, not stopped: new
  work gets a new process, and the old one goes once it has neither
  (#5162). Nothing polls between turns.

- **Usage comes from local journals** (ADR 0043). `harnesses.usage`
  returns tokens and estimated USD API cost for a half-open interval of up
  to 90 days, defaulting to 24 hours, with UTC-day, Harness and model rows.
  `read: true` first scans Claude Code and Codex journals; an open window
  also causes a scan every minute. `[usage] read = false` stops reading;
  previously counted totals remain available. Each request of each file is
  a row of a ledger, by digests alone, and the ledger's sums by hour and
  session are kept beside it, made again in the same transaction. A view
  adds the hours and reads the ledger only where its interval cuts one.
  A file whose size and time stand as they were read is not opened. An
  answer waits at most a second for the scan it asked for: a longer one,
  as a machine's first, goes on with the newest files first, `counting`
  says so, and `usage_changed` follows. A scan that found nothing new
  writes no fact. Records older than 92 days are pruned.
  Each journal folder in `kinds.rs` names its decoder. The scanner owns
  complete lines and offsets. The decoder owns request identity, token
  categories and the state to resume. Claude Code counts advisor calls
  separately and skips local placeholders. Codex uses
  `token_usage_record` requests and treats the same turn's `token_count`
  as a baseline. Older sessions use the last request or, when absent,
  the change in cumulative totals. Cache reads and writes are both
  included in Codex input, and reasoning is already in output.
  At the start of a fork, the decoder skips the burst of inherited
  counters (less than a second apart, a heuristic). Older cursors rebuild
  on the next read when one batch can replace what was already counted.
  Larger journals continue from their old counters, so their earlier
  history keeps the previous calculation until it ages out.
  Repeated records and entries sharing a folder count once. The store
  retains counters and session identifiers, never conversation text.
  Whose it is (ADR 0216): who starts a session says so with
  `Harnesses::ran`, the entry, the Project and the Task, at each turn and
  for the turns from before as a Project opens, which say nothing of the
  time before the first run known. `usage/runs.rs` keeps the
  changes, and a view gives each hour to who had the session then, or
  reads the hour's ledger where it changed hands within it. A Codex
  sub-agent's session is its root's. A session that went on in another
  account's folder has its copies counted once. What Banda did not run is its
  folder's one entry's; in a folder several share it is `outside`, under
  the first. `by_task: true` parts the rows by Task, for a Person with
  Write (another gets the ordinary rows), and `split_sessions` does too.
  Usage opens on **All machines** (ADR 0213). “Usage for” picks one
  machine for the whole page. Accounts with the same Harness and address
  are one line, with what all their machines spent. Without an address
  they stay separate. Unreachable or refused sources leave a visible gap
  and no comparison.
  For a Person with Write, `split_sessions: []` adds an opaque session
  key to each engine's rows. For sessions in common, the Window asks for
  the keys in that list and gets one row per request or prompt with an
  opaque record key. It counts copies once, keeping both continuations. The bar uses the same join for its last 24 hours and 7 days.
  It is one page (ADR 0216), and `pageOf` makes all of it from one set of
  rows: the sum in **Cost** or **Tokens**, the days by Harness, a section
  for each Harness with a line for each account, and where it went, by
  Task, model or machine. The limits stand at once and the sums join
  them. Usage knows a Task's ID alone: the agents App says its title in
  the Slot `usage.task`. Codex plans follow
  [its status display](https://github.com/openai/codex/blob/927d8ba2f91af85b9d8d87299693df3791c7a184/codex-rs/tui/src/subscription.rs),
  with the account's limit taking precedence over a model's.
  A line shows the account's fullest limit and opens to show each, its
  pace, the exact reset, its machines and the last read. After a reset,
  the engine's zero says "Awaiting read" until confirmed. The bar's
  popover has shorter lines (`LimitRow`), by Harness over all machines,
  for the accounts with limits alone (`rowsOf`), under what is out or
  about to be (`noticesOf`); a press opens the same facts. A limit has a colour only while it asks something of the
  Person (ADR 0223, `callOf`): yellow from `warn` where it runs out
  before its reset, red where a Harness has no account with room.
  The first read asks for a scan before querying the preceding interval.
  Every minute and on a change of sources the Pane reads again. An
  incomplete read or missing price is visible and suppresses the
  comparison.
  Usage is not an Agent tool. It describes all local sessions, including
  those outside Banda. Price data ships with the engine and collection
  makes no provider request.
- **The accounts' window is this module's** (P5-4, #4702):
  `pane/src/accounts/` draws Settings → Agents' accounts, an account's
  page, signing in and setting a Harness up. Settings reads the starting
  Account from the same `harnesses.starts_on` answer as a new Task.
  That choice comes first, above the directory. The selected machine’s
  cards and account page use its shared limits (`Limits.also`), distinguish
  an unavailable reading from zero and mark a failed refresh.
  It fills the agents App's
  places (`fill.tsx`): `settings.accounts`, `task.signin` on a turn,
  `task.signin_elsewhere` for a login another machine has, and
  `task.connect` as "Connect an Agent". Its account page leaves
  `account.starts` to the agents App, which says what a new Task on the
  account starts with. It names no word of the agents module: how much
  each account is used, and the call that runs a turn again after a
  sign-in in a terminal, come as the slots' props.
