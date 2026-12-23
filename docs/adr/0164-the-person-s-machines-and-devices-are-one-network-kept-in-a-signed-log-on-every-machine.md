---
status: accepted
date: 2026-12-06
---

# The Person's machines and devices are one network, kept in a signed log on every machine

_It serves [what we build](../what-we-build.md), story 1 (every machine
from every device) and principles 5 (machines are peers) and 6 (Banda
Cloud is a convenience, never required). It amends ADR 0083, decision 6,
ADR 0082, decision 15, ADR 0081, decision 2, and ADR 0124 and ADR 0152,
decision 6 each. The research behind it is
[the Person's network](../research/2026-12-06-the-persons-network.md)._

Roma, on 2026-12-06, after a hand test of ADR 0152 on arc, the Mac and a
phone (translated): "what we wrote is not a deep module ... we must look
again at the whole of it and make it one deep module, for devices,
machines, connections and doors", and "so that Banda Cloud lies easily on
what we build now, as one link of one concept".

## Where it stands

Which machines and devices are the Person's is kept in eight records in
four processes: `devices.json` and `guests.json` in each engine,
`hosts.toml`, `host-keys.json` and `host-doors.json` in each desktop's
main, the machines a window hands in main's memory, the CLI's
`cli-hosts.json`, and a browser's IndexedDB. The page joins them, calling
each machine it has live in turn, and only while Settings is open. No
call removes anything across the machines: a machine removed on one
returns through another's handed list, and a device removed on one stays
paired on the rest (#2310). Each engine mints its own owner, so ADR 0081's
one PersonId is not built.

## Decision

Roma's choices of 2026-12-06, asked in the chat: the list lives in every
engine and the engines share it (1A), a machine already the Person's
vouches for another (2A), and the names and rules below as the research
proposed them.

1. **The Person's network.** The Person's machines and devices, the log
   that says which they are, and the routes by which they reach each
   other are one thing, the network, and one module of the engine,
   `network`, grown from `devices`. Its calls are the one door to it for
   the window, the CLI and an Agent.

2. **Who is who.** A machine is its host key and a device its device key,
   as ADR 0124 made them. The network's first entry names it with one
   PersonId, the Person's across all their machines (ADR 0081, decision
   2): the first machine's owner, so nothing a machine kept changes as
   its log begins.
   - _Amended 2026-12-23 (#2771; Roma, "Да, новый номер." ("Yes, a new
     number."), 2026-12-23, asked «Машина, убранная из сети: начинать
     новую сеть под новым номером, а не под номером владельца?» ("A
     machine removed from the network: is it to begin a new network by a
     new number, and not by its owner's?")):_ a machine removed from its
     network begins the next one by a new PersonId, not by its owner's.

3. **One record: the network's log.** Its entries add a member, remove
   one, rename one, or say a machine's doors. Each is signed and names
   the entries it follows, so two machines that write while apart make a
   small graph of hashes, which joins again when they meet. The members
   are the log read through. Every machine of the network keeps a copy in
   its state. `devices.json`, the handed machines, the guests of a move
   between the Person's own machines, `hosts.toml`'s list of machines and
   a browser's list of them become views of the log, or go.
   - _Amended 2026-12-12 (#3045; Roma, "A. Сначала одно место" ("A. One place first"), 2026-12-11):_ a
     machine's `doors` entry says its relay too, an optional `relay`
     beside its doors, from its `machine.toml`. An entry from before has
     none, read as no relay named, and an engine from before skips it. A
     relay is an address, no secret: every machine and device of the
     network reads it, as it reads the doors. The machines a device
     reaches are the log's members with their roads, and beside them the
     machines handed to it at a door outside the network (`handed.json`,
     ADR 0152): the engine keeps both, and `network.machines` says them.
     `hosts.toml`'s relay rows and `host-doors.json` move into them at a
     first start, and go.
     _As built 2026-12-19 (#3045, 4c-2b):_ they move, and stay on disk,
     read once and written no more, for a Stable from before to go back
     to; a later slice takes them out.
   - _Amended 2026-12-23 (#5215; Roma, "Да, записывать." ("Yes, write it
     down."), 2026-12-23):_ a machine says the ID its owner goes by on it,
     an entry `owner`: the one it minted before it joined (ADR 0179,
     decision 19), a random number with no name, address or key. Every
     machine of the network reads what was recorded under that ID as the
     owner's, so a Project moved between them keeps whose it is. A machine
     says its own ID and no other machine's, while it signs, and the entry
     stays once it is removed. An ID that a member of the machine has, or
     had, is theirs and is not read as the owner's. The ID of the network
     itself, from its first entry, is the owner's even if a former member
     had it. An engine from before keeps the entry and reads nothing of it.

4. **Who signs.** A machine of the network signs, and vouches for the
   machines and devices it adds. A device signs nothing: a gesture on it
   (Allow, Invite, Remove, Rename) is signed by the machine it acts on,
   and the entry names the device. So a phone removes a machine as a
   desktop does.
   - _Amends ADR 0083, decision 6_: until the Person key comes, a machine
     vouches for another, and adds a device. The Person key comes later
     as one entry that makes it a signer, and the entries after it take
     signing from the machines. The format, the sharing and the rules
     stay. Banda Cloud still adds no one.

5. **The rules, few and the same everywhere.**
   - An entry counts only where its signer was a signer at the entries it
     follows.
   - A removal wins over whatever was written at the same time.
   - A key removed never comes back. A machine removed joins again with a
     new host key, which Banda makes for it; a device, with a new device
     key.
   - The last machine of a network is not removed.
   - _As built, 2026-12-06 (#2313, step 1):_ a device's key comes back by
     an `add` that follows its removal, the Person's gesture of pairing
     it again; an `add` beside the removal, which does not follow it,
     counts for nothing. A desktop and the CLI keep one key for every
     machine, so a new key for a device waits until the window reads the
     network (step 3). A machine's key stays as above.
   - _Amended 2026-12-12 (#3039; Roma, "A. Своё окно живёт" ("A. Its own window lives"), 2026-12-12):_ a
     window its own machine's main pairs again after its key's removal,
     an `add` that follows the removal and whose `window_of` is its own
     signer, counts at that machine alone: the others read its key as
     removed still. Only the Person's pairing with a code at a door, an
     `add` with no `window_of`, brings the key back on every machine. An
     engine from before this rule reads that `add` as the network's, so
     the removal holds on every machine only once each runs an engine
     with it (#3078).

6. **The machines share the log.** Whenever two machines of a network
   meet, at either's door, they say which entries they have and send what
   the other lacks, so a machine that was away learns of a removal from
   the first one it meets. A device that reaches both carries entries
   between them; it makes none, since it signs nothing. A machine of the
   network is let in at another's door for that, and for a move as ADR
   0125 says, and for nothing else.
   - _Amends ADR 0082, decision 15_ ("hosts never talk to each other"):
     the network's log goes between machines, as a move does since ADR
     0125.
   - _Amended 2026-12-08 by ADR 0166, decision 6:_ it is let in for one
     thing more, a command a Project of its delivers to a Project of
     this machine, as an Agent's message to a Task. Its frame says so
     (`carried`: the Project it comes from and the Agent that wrote);
     the kernel runs it as that Agent's, never the Person's, in a method
     that takes what another Project brings, and says which machine
     brought it by the key that opened the session.

7. **The door lets in by the log.** A device the log has as a member is
   let in at every machine of the network, and one it removed at none.
   The ways in stay ADR 0152's (asking at the door and Allow, an
   invitation, the console, an ssh login), each ending in one signed
   `add`.
   - _Amends ADR 0124 and ADR 0152, decision 6 each_: a device is handed
     no machines; it reads the members, with their doors, from any
     machine it reaches.
   - _Amended 2026-12-12 (#3039; Roma, "A. Своё окно живёт" ("A. Its own window lives"), 2026-12-12):_ a
     window is never shut out of its own machine's engine: removed there
     or on another machine, its main pairs it again at once, which stays
     local by decision 5. Another machine refuses a removed key, by any
     ID it gives, in the words "This device was removed from this
     machine. Pair it again.": its door tries the removed devices' keys
     against the `hello`'s signature, so the `hello` does not change.
     How a machine is removed stays as Roma chose on 2026-12-09 (variant
     A, below): this note is a device's removal alone.

8. **Routes apart from membership.** A machine says its doors in the log,
   as it knows them. What one device alone knows, as an ssh alias of its
   own `~/.ssh/config`, stays on that device: `hosts.toml` keeps the ssh
   settings the Person wrote, by machine, and lists no machine. One route
   part in each client tries the roads in order (loopback, tailnet, ssh,
   later direct and iroh) and decides only which road and whether a
   machine is live or away: it keeps no list of its own. What is near, as
   `devices.nearby`, stays a suggestion that ends in an asking.
   - _Amended 2026-12-12 (#3045; Roma, "A. Сначала одно место" ("A. One place first"), 2026-12-11):_ on a
     desktop the route part is its machine's engine. It goes to each
     machine itself, the tailnet's door first and then the relay, by the
     device's key, and keeps one state for it, connecting, live by a
     road, away, or refused in the door's own words, which
     `network.machines` carries. Main opens the road the engine names,
     and the page shows the state: neither judges. The ssh road stays
     main's until an issue of its own moves it.

9. **Stable and Dev are two networks.** Each channel of Banda on a
   machine has its own host key and log, as it has its own door today.

10. **Banda Cloud is one more of each, and signs nothing.**

    | Layer | What Banda Cloud adds | What it never does |
    | --- | --- | --- |
    | who is who | an account at `auth.banda.so`, to find the Person's network from a new device | sign, or stand for the Person |
    | the log | a copy of it, a mailbox that hands a machine back from away what it missed, and carries an invitation to a phone | add or remove a member |
    | routes | iroh's relay and discovery by host key; a push gateway | open an engine: the door's handshake runs over a relay as over any pipe |
    | members | a machine in the cloud, one VM per Person, a member as any machine is | be a home: it is a peer that is up more (ADR 0101) |

    The Person hosts each of these themselves on a machine of theirs
    (principle 6): any machine of the network keeps the mailbox, and a
    relay is one program.

11. **Rights.** Reading the members is `Read` on the machine. Adding,
    removing and renaming one is `Manage` there, a gesture of the Person
    on one of their devices: ADR 0162 leaves an Agent's `Manage` at its
    Project, so an Agent reads the network and changes nothing of it.

## As built

- _2026-12-07 (#2313, step 2, the engine):_ a machine joins in two calls
  a device that reaches both carries, `devices.admit` on a machine of the
  network and `devices.join` on the one that joins, which keeps the
  network's log from then on and adds its devices to it; `devices.take`
  brings two machines' logs to the same. Each machine's sessions still
  act as its own owner, whom its Projects name: the network's PersonId
  names the Person across machines, and no store is rewritten (it settles
  the first point below). Of two machines that remove each other while
  apart, the one longer in the network stays, and a machine is removed
  on another machine, never on itself. A device the network had already
  keeps the ID the network gave it, on the machine that joins too, whose
  own window says it is its own by an entry `window`. The machines do
  not yet reach each other's doors themselves: a device carries the
  entries.

- _2026-12-07 (#2313, step 2, the window):_ the window is the device
  that carries: a machine added in Settings and the machine the window
  is on become one network, the one alone in its network joining the
  other's, and a device allowed, invited or removed on one machine is
  handed to the others of its network by the log, which fixes #2310
  there. A machine removed in Settings stays in the network still: that
  is the next step.

- _2026-12-07 (#2313, step 2, Remove):_ Remove in a machine's row asks
  how far, the window alone by default: "From this window" leaves it in
  the network, and "From your network, for good" removes it there, on
  the machine the window is on, and hands the removal to the machines
  the window reaches, the removed one too. One that did not answer is
  named, and trusts the removed machine until an entry reaches it.

- _2026-12-07 (#2313, step 3, the engine's members):_ a machine says
  its doors in the log, an entry `doors` that names all of them and
  that only its signer's doors are read from, eight at most; an engine
  from before it keeps the entry and reads nothing of it. The members
  are a stream, `devices.members`, with `Read` (decision 11). The handed
  lists and `devices.machines` stay until the window reads the members.

- _2026-12-07 (#2313, step 3, a device reaches the members):_
  `devices.machines` answers from the network: each other member that
  says a door, at the first it says, as the device the caller is here,
  then what it was handed that is none of them: a machine from before
  the network, or a member that says no door, which an engine from
  before the log said doors cannot be told from. So the window's
  main and a browser, which reached what `devices.machines` said
  already, reach a machine that joined with no one handing it, and
  neither changed. A machine the network removed is handed to none any
  more. A member that has not taken the device's entry yet refuses it
  at its door until a window shares the log, or the engines do.

- _2026-12-07 (#2313, step 3, the engines share the log):_ decision 6
  is built. A machine comes to the door of each other member that says
  one, by the doors in the log, on the tailnet: as the log changes
  here, at its start, and every ten minutes. It says `hello` by its
  host key, as the device that key makes it (`DeviceId::of_machine`), which
  both know with nothing said before, and the door lets it in as a
  guest of ADR 0125 in a Project that is none, for a minute. It reaches
  `devices.meet` alone, which takes the log it says and answers the log
  here, and refuses every caller that is no machine of the network: a
  device, and a machine expected for a move. A machine the network
  removed is let in no more, so it learns of it from a device, as
  before. A member that says no door is met when it comes here; an
  engine from before this refuses, and is asked again at the next
  round. The window still carries the log too.

- _2026-12-08 (#2313, step 3, the module's name):_ the module is
  `network`: its id, its folder `platform/network`, its crate, its
  methods `network.*` and its types in the contract. It says it was
  `devices` (`was`, ADR 0085, decision 12), so its methods answer by
  `devices.*` too, and what a log holds under `devices` reads as its
  own; Roma chose that over ADR 0138's renaming at once. What asks
  another build than its own still asks by `devices.*`: the window,
  the CLI, a Task's move and the machines' meeting, so a build from
  after this works with an engine from before it, its own while that
  waits to restart too (ADR 0119, decision 6). The contract's
  `Methods` types both names. They ask by `network.*` once the
  machines have this build, with `banda network …` (step 4).

- _2026-12-17 (as built):_ a machine the network removed learns of it
  from a device, and from the machines of the network, which meet it
  once more.

## Not decided here

- How a machine that joins a network keeps what its own store recorded
  under the owner it minted before: decided with the step that shares
  the log.
- Where Banda Cloud's services run (ADR 0081, decision 9): decided with
  the step that builds them.
- A recovery code, and the Person key's own entry: ADR 0083's, as it
  comes.

## Consequences

- One answer to which machines and devices are the Person's, the same on
  every machine, and a removal that holds everywhere.
- The page stops joining machines: `bringIn`, `spread`, `pairOn` and the
  handed lists go, with most of main's `hosts.ts`.
- One rule each for a door's address, a host key, a name and the signed
  frames, written in Rust and generated for TypeScript.
- Machines talk to each other for the log, at their doors only.
- Banda Cloud, when it comes, is a member, a route and a mailbox, and
  nothing the network needs.

The work goes in slices, each to try on machines: its plan is #2313.
