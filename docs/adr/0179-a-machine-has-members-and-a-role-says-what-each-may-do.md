---
status: accepted
date: 2026-12-09
---

# A machine has members, and a role says what each may do

_It serves [what we build](../what-we-build.md), principle 5 (a company
is one more machine in the network, and the order among people comes
from access rights), principle 6 (it runs on the team's own computer)
and principle 8 (built for one Person first, in the shape of a network).
It is the members ADR of the `server` track's plan (#2567), phase 3b of
[the refactoring plan](../research/2026-12-07-deep-refactor-plan.md)
(§5.4, §5.5), and carries Roma's answers of 2026-12-09, given in the
chat and kept in #2567. It changes ADR 0001, decision 8 ("the owner may
do everything"), and ADR 0162, decision 2 (an Agent's reach), and adds
to ADR 0164, decision 11 (the network's rights)._

**What a role means, said first.** On a team's machine every member
who may run a program runs it as that machine's OS user: a terminal, a
git command, and every Agent a member writes to. So whoever has `Run`
reads all that user reads: every Project's folder, the team's keys and
sign-ins, and the engine's own state, the owner's secret in
`engine.json` among it, which acts as the machine's console. Until the
fence keeps the engine's state out of a program's reach (ADR 0083,
decision 1, suspended by ADR 0115), **a member can make themselves an
admin**, and the border between member and admin holds against a
mistake, not against a member who means harm. Members of a team's
machine trust each other with its data; what is private to a Person
lives on that Person's own machine. The window says this where a member
is added.

## Where it stands

- `access::decide(participant, right, owner, trusted)` is the one place
  that decides (ADR 0001, decision 8; ADR 0002, decision 9). The Person
  who is the machine's owner may do everything; any other Person is
  refused. An Agent has `Read` and `Write`, and `Manage` where its
  Person trusts its Project (ADR 0162).
- Six rights, named by each of 314 methods: `Read` 114, `Write` 116,
  `Manage` 50, `Run` 25, `Decide` 8, `Trust` 1.
- `Manage` holds two levels. A Project's: `projects.create`, `add`,
  `update`, `remove`, `copy`, and a Task's `archive`, `unarchive`,
  `delete`. The machine's own: Harness accounts and keys, the network
  (`invite`, `allow`, `remove` and the rest), updates.
- Each engine mints its owner's PersonId as it first starts; the
  network's log names that Person (ADR 0164, decision 2), each device's
  record names a Person (`Device.person`), and every device acts as the
  owner, as the network's `owner` says
  (`platform/network/engine/src/lib.rs`). Each Project's `project.json`
  names its owner.

## Decision

Roma's choices of 2026-12-09.

1. **A machine has members.** A member is a row the kernel keeps in the
   machine's store: the PersonId the invitation brought, a name, a role,
   who invited them and when. Each change is a fact of the kernel's, and
   the members are those facts read through. A device's record names its
   Person already, so a device's session acts as that Person and takes
   their role; a device whose Person is no member is not let in.
2. **`decide` stays the one place, and takes a role.** In place of the
   owner it takes the caller's role on this machine, from the members:
   `decide(who, right, standing)`, where `standing` holds the role, or
   none, and whether the Project is trusted. A Person's own machine is
   the same table with one member, an admin: there is no team mode beside
   it.
3. **Three roles: admin, member, viewer.** No role of owner.

   | | viewer | member | admin |
   |---|---|---|---|
   | `Read` | yes | yes | yes |
   | `Write`, `Decide`, `Run`, `Trust`, `Manage` (a Project's) | no | yes | yes |
   | the machine itself (the seventh right, below) | no | no | yes |

4. **A seventh right, for the machine itself.** Members, invitations,
   devices, keys and accounts, updates name it, and only an admin has
   it. `Manage` stays a Project's right, and a member has it.
5. **The role is the machine's.** A member sees every Project of the
   machine. A Project for some members only is a setting for later, built
   when someone asks.
6. **The team's machine is nobody's Person.** It is `banda serve` as an
   OS user that is the team's (§5.5 of the plan). Its first admin is
   given from its CLI, at its console, by an invitation with the role
   admin; after that, admins invite.
7. **`Run` is no border between members**, as the first paragraph says.
   It is not taken from a member: git's `stage`, `switch` and `branch`
   need it. For the same reason, refusing `Trust` to a member who has
   `Run` would protect nothing, and a member has `Trust`.
8. **One PersonId for a Person.** The invitation brings the PersonId the
   Person's own machine has (ADR 0164, decision 2), so the Person is one
   on their machine and on the team's. What a machine recorded under the
   id it minted is read through a table of the names a Person had there;
   no log is rewritten.
9. **An invitation is one mechanism with two carriers**: a link an admin
   hands over (ADR 0152, decision 3; ADR 0177, decision 5), and later the
   Banda account, by e-mail. Both carry the machine's host key, its
   relay, the secret, and the role it offers. The role is recorded and
   changed on the machine, never read from the account or the carrier.
   On a machine bound to a Banda account (ADR 0178), a member's other
   devices come in by their tokens; with confirmation on, a device of the
   same member already in confirms a new one, and an admin only when the
   member has none left (Roma, #2569). That and decision 15 are one rule: a
   Person vouches for their own devices.
10. **An Agent never has more than its Person.** An Agent's rights are
    today's, and never more than its Person's role on the machine: an
    Agent of a viewer's Task has `Read`. ADR 0162's reach, "all the
    Person's Projects", becomes all the Projects its Person's role
    reaches. _Changes ADR 0162, decision 2._
11. **Small, and few settings.** A team is up to ten people. No setting
    narrows a role until someone asks for one. No engine is put to sleep
    and woken by a dial, and no limit is set per engine beyond what a
    systemd unit has. An identity from outside (OIDC, P3-15) stays later.
12. **The words.** "Banda account" is what one signs in to Banda Cloud
    with; "member" is a Person in a machine's members; "computer" is the
    hardware, which holds several machines. The glossary takes them in
    the PR that builds decision 1.

### What Roma chose, 2026-12-09

The eight questions this ADR asked, each answered with its pick (#2567,
the last comment). What was not chosen is said in a line.

13. **The seventh right is `Administer`.** Only an admin administers the
    machine: the right and the role say the same word.
    _Not chosen:_ `Govern`, `Keep`, `Host` (which collides with ADR
    0081's "a host").
14. **These methods move from `Manage` to `Administer`,** by module, from
    the methods tables on `main` (2026-12-09): 52 `Manage` methods there,
    with the three the `apps` module declares for an App (`export`,
    `purge`, `books`), against the 50 counted in #2567.

    | Module | Moves to `Administer` | Stays `Manage` (a Project's) | Becomes `Read` (the asking device's own) |
    |---|---|---|---|
    | `projects` (kernel) | | `create`, `add`, `browse`, `foreign`, `update`, `locate`, `remove`, `find_sign`, `copy`, `uncopy` | |
    | `agents` | | `set_inbound`, `archive`, `unarchive`, `delete` | |
    | `harnesses` | `account`, `setup_start`, `setup_cancel`, `sign_in`, `sign_out`, `add_gateway`, `set_key`, `api_key` | | |
    | `network` | `list`, `add`, `remove`, `log`, `admit`, `join`, `take`, `meet`, `remove_machine`, `asking`, `allow`, `refuse`, `serving`, `nearby`, `invite` (but decision 15), `hand`, `expect`, `leave` | | `machines`, `push_to`, `push_try`, `front`, `elsewhere` |
    | `updates` | `restart`, `app`, `later`, `take` | | |
    | `apps` | `export` (all an App holds), `folder.purge` | | |
    | `screen` | `books` | | |

    - `browse` and `foreign` read the machine's disk to add a Project; a
      member has `Run`, which reads more, so they stay with `create` and
      `add`.
    - The five that become `Read` say only where the asking device is, or
      where a push reaches it: a viewer's device needs them too, and the
      handler acts on that device alone.
    - **The machine's settings** (`machine.toml`, `harnesses.toml`,
      `sharing.toml`; ADR 0101, decision 3), written today through
      `keys.settings_set` under `Write`, need `Administer`: the settings
      module asks it by the file, as the right is asked now by the
      method. The Person's and the device's files stay `Write`.
      _Amended 2026-12-18 (accepted by Roma, 2026-12-18):_ the harnesses
      module's `update_account`, `set_start` and `set_models`, which
      write `harnesses.toml` and `agents.toml`'s `start` and `models`,
      ask `Administer` too. That narrows ADR 0104, decision 4: an Agent's
      pass answers the first two where its Person may administer the
      machine and trusts its Project.
      _Amended 2026-12-18, as built under Roma's answer «Дверь в ядре» of
      that day to the Question on settings by role (#4198):_ a key's class
      says who changes it. The machine's own keys, in any file, ask
      `Administer`. The owner's copy and the machine's window's keys are
      the owner's alone (`Call::as_owner`), an admin's no more than a
      member's. It supersedes the interim #4202 put the same day, under
      which a Person changed any file by `Administer`.
      _Amended 2026-12-20 (Roma, 2026-12-20: «A. Участник сам, только
      свой аккаунт.»):_ a member connects, signs in to, renames, turns
      off, signs out of and removes the account kept for them (decision
      18) themselves, and an admin is not needed for it:
      `connect_account`, `update_account`, `remove_account`, `sign_out`
      and a sign-in's methods ask `Write`, and the harnesses module lets
      a member reach only the entry kept for them. Every other entry, and
      `set_start` and `set_models`, still ask `Administer`.

    _Not chosen:_ leaving `settings_set` at `Write` until a team asks, so
    that a member could turn the relay off or rename the machine.
15. **A member adds a device of their own by an invitation for
    themselves.** `network.invite` takes whom it is for: with none, the
    caller. Inviting oneself needs only `Read` on the machine, and the
    device it lets in names the caller's PersonId and takes their role;
    inviting another Person, or offering a role, is `Administer`. An
    invitation never offers more than its maker's role. `allow` of an
    asking stays `Administer`, as an asking names no Person. ADR 0178
    says the same for a machine bound to a Banda account (decision 9):
    one rule, a Person vouches for their own devices.
    _Not chosen:_ only an admin adds a device; a device let in through
    the Person's own machine, which vouches for it (it needs the team's
    machine to trust another network's log).
16. **A viewer opens what is `Read`, and no terminal.** A Task's stream,
    a file's bytes and a diff are `Read`; a terminal's `watch` stays
    `Run`, as its screen shows what is typed there, secrets too. The
    window shows a viewer no terminal Pane and no composer.
    _Not chosen:_ `watch` as `Read`, with only typing (`write`, `open`)
    left `Run`.

    _Added on 2026-12-17, after this ADR merged
    ([#3418](https://github.com/0x1oceanlabs/banda/issues/3418#issuecomment-7800583387)):_
    Roma's word on what a viewer is given. A Project's files, `.env`
    among them, and the invitation tells the admin so; nothing inside a
    `.git` folder, the repository's own. An Agent's tab in the browser,
    live; not one handed to a Person to sign in. The Agents' Accounts by
    their names, never their addresses.
17. **A Question is asked of the Person the turn works for,** who is
    called; another member's `Decide` is refused with "the Person this
    turn works for answers it". A Project's setting, `questions = "turn"
    | "any"`, lets any member with `Decide` answer, the first answer
    winning; it is built with P3-14, where a shared Task says who wrote.
    _Not chosen:_ one setting of the machine for every Project.
18. **A turn uses the machine's model access by default:** its Harness
    account, key or gateway, which an admin sets. A member's own sign-in
    on the team's machine is kept as theirs (P3-7: a sign-in is asked
    for someone) and is used for their turns over the machine's once
    they choose it; the window says, as they sign in there, that every
    member with `Run` can read it. Built after P3-7; until then, the
    machine's account only.
    _Not chosen:_ never keeping a member's own sign-in on the team's
    machine.

    _Added on 2026-12-11, after this ADR merged (#2950):_ Roma kept this
    default ("B. Доступ машины") over a turn that does not start without
    the member's own sign-in. The GitHub token and the ssh agent a
    member's Agent pushes with follow the same rule (in Roma's words:
    "давай гибко два варианта не будем ограничивать так же и с
    аккаунтами"): the machine's by default, the member's own once they
    connect it and choose it; Banda forbids neither. A turn says whose
    Harness account it runs on, and a push whose token or key it goes
    with, where the member sees it. Whether an admin may keep a team's
    members to their own sign-ins alone, by a setting and never by
    default, is not decided here.
19. **A machine with one owner migrates to one member.** As an engine
    that knows members first starts on a store without them, the kernel
    writes one: the owner's PersonId, role admin, invited by nobody.
    Every device names that Person already, so nothing else changes.
    `project.json`'s `owner` stays as written and is read as who made the
    Project; nothing is rewritten, and an engine before this one reads
    the same files. A machine that joined the Person's network keeps the
    PersonId it minted, which decision 8's table of names maps to the
    network's.
    _Not chosen:_ replacing the minted PersonId with the network's in the
    stores, once: a rewrite decision 8 refuses.
20. **Two checks hold the border,** in the PR that builds decision 4:
    1. a test over every module's methods table: each method decision 14
       moves names `Administer`, and no method of a Project's module
       does;
    2. an architecture test that no file outside `kernel/src/access.rs`
       compares a Person with the owner: today's 18 calls of `owner()`
       outside tests go in its list, which only falls, as P3-1 (one
       caller of `decide`) and P3-8 (a Person's own marks) take them out.

### Roma's word after S2a, 2026-12-09

Decision 14 left out the machine's own files and the Harnesses' accounts
that an Agent changed through its tools, under `Write`. Roma decided:

21. **An Agent stands as its Person does.** The machine's own files,
    `machine.toml`, `harnesses.toml` and `sharing.toml`, and the
    accounts' tools (`connect_account`, `login_account`, `login_input`,
    `login_cancel`, `login_finish`, `remove_account`,
    `account_keep_login`) need `Administer`. An admin's Agent has it in a
    Project its Person trusts, a member's Agent never, and an Agent in a
    Project its Person does not trust is refused, as it was not before
    (ADR 0162's rule for `Manage`). A Task in No Project is trusted.
    The refusals say what is missing: "Only an admin of this machine
    changes this.", and "… in a Project its Person trusts." The tools
    stay in every Agent's list and are refused as they are called.
    _As built 2026-12-18 (#4218):_ the refusal names the machine as it
    is called now and its owner: "Only the owner or an admin of arc
    changes this."
    _Amended 2026-12-20 (Roma, 2026-12-20: «A. Участник сам, только свой
    аккаунт.»):_ the accounts' tools ask `Administer` for every entry but
    the one kept for the member who calls (decision 14, as amended that
    day). It is the member's own to change, not their Agent's: a
    member's Agent is refused it still.
    Until the Person a pass is for is written in it (S3, P3-9), an
    Agent's Person is the machine's owner, its one member.

### Roma's word on the owner's row, 2026-12-10

What may be done to the Person who set the machine up was left open
(#2771). Roma chose variant A of the mock:

22. **The Person who set the machine up is always its admin.** No one
    changes their role or takes them out: the engine refuses
    `members.role` and `members.remove` for them, with "The Person who
    set this machine up stays its admin: no one changes their role or
    takes them out.", and their row in Settings shows no role list and
    no Remove. The rule that the last admin stays one folds into this:
    the machine always has this admin. An engine reads them as an admin
    whatever an older engine's facts say.
    On a machine under `banda serve`, that Person is the one the engine
    names for the machine's user in its system. This gives them no power
    they lack: whoever has that user reads and changes everything on the
    machine already. Handing the machine to another Person is not built:
    no one asked for it.
    _Not chosen:_ letting another admin change or remove them, held only
    by the last-admin rule.

### Roma's word on the owner's name, 2026-12-10

A member read the Person who set the machine up as "Owner", which reads
as a role, and that Person had no name to give (#2771). Roma chose
option (c) of the mock:

23. **The owner names themselves once.** The first invitation of a
    member asks their own name too, while they have none here; it is
    kept as any member's name, a fact `changed` as `members` with the
    name. The call is `members.name`: an admin names themselves, again
    too, a Person's alone (`Administer`); the window asks it once, and
    no button of it names them elsewhere. Until they do, the others
    read them as "{machine}'s Person", never as a role; on their own
    window they are "You", named or not.
    _Not chosen:_ the machine's name alone (b) for good, and asking at
    setup, before anyone needs the name.

## Not decided here

- Where a member's own sign-ins live and how a turn picks one: P3-7.
- What a computer's admin sees across its machines (Roma, #2567: who is
  in, and each machine's health, version and size): P2-17.
- A Project for some members, and any setting that narrows a role.
- Programs run apart for each member, an OS user or a box (ADR 0084,
  P2-10): what would make `Run` a border.
- ADR 0112's draft (#1440) is about an Agent's access to its Project,
  how far it is trusted and where it runs, not about members: it is not
  folded in here.

## Plan

The plan's steps of phase 3, in this order, each a slice of #2567:

1. P3-1: one caller of `decide`, with `Standing`; the owner is a role
   admin, so nothing changes for anyone.
2. P3-10: the members, the seventh right and its check (decisions 1 to 4,
   13, 14 and 20), and the migration (decision 19).
3. P3-9: one PersonId and the table of names (decision 8).
4. P3-11: an invitation names a Person and a role, and one for oneself
   (decisions 9, 15); the team's first admin from its CLI (decision 6).
5. P3-8 and P3-14: a Person's own marks, and a shared Task says who
   (decision 17).
6. P3-7: a sign-in asked for someone (decision 18).

## Consequences

- One function still decides, and the owner leaves the kernel's types:
  a Person's machine and a team's are one code.
- Every machine's store gains a table; a mistake costs a migration, so
  the first team runs it on the team's machine alone.
- The honesty of the first paragraph stays until the fence holds: a
  member is trusted as one given a shell on the team's computer.
