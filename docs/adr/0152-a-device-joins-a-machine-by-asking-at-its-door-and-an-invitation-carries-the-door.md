---
status: accepted
date: 2026-12-04
---

# A device joins a machine by asking at its door, and an invitation carries the door

_Accepted by Roma on 2026-12-04, with each of his three calls as
recommended (at the end). It serves story 1 and principles 5, 6 and 9 of
[what we build](../what-we-build.md). It amends ADR 0124, decisions 4 and
6, and builds no part of ADR 0083, decision 6 (the Person key), which
stays the end shape of who is the Person's. Code is cited from main at
`a38ac858`._

Roma, on 2026-12-04 (translated): "what problem can come up for someone
who is not a developer? How do we make it convenient while there is no
Banda Cloud?", and then: "let us do it beautifully as computer science
has it, but convenient for the user."

**Where it stands.**

- **The road is one, the way in is not.** Every client reaches every
  machine at its door by its own key (ADR 0124). A browser or a phone
  joins by `ask` and a code the Person allows. A desktop joins another
  machine only by its ssh login: `ssh <machine> banda devices add --key …`
  (`pairCommand`, `client/desktop/src/hosts.ts:685`). Main signs a
  `hello` and nothing else (`helloTo`, `client/desktop/src/key.ts:36`), so
  a desktop cannot ask.
- **A machine in a desktop's list is an ssh name.** `hosts.toml` holds
  `name`, `ssh` and `banda` (`HostEntry`, `client/core/src/device.ts:71`).
  The door on the tailnet is found only through ssh first (`servedAt`,
  `hosts.ts:2059`), though once found it needs no ssh.
- **So adding a machine asks of a Person** an ssh key, an ssh config, and
  a login on that machine. On 2026-12-04 a machine of Roma's own tailnet
  refused him: `Permission denied (publickey)`. A Person who does not
  write code has none of the three.
- **A door is served only by hand.** The engine reads `tailscale serve
status --json` and never runs `tailscale serve`
  (`platform/devices/engine/src/served.rs:69`). The door listens on
  loopback alone (`engine/src/serve.rs:423`).
- **A device trusts the host key it first hears.** "It is no guard against
  someone between the device and the door" (ADR 0124, as built, SE5). The
  code ties an Allow to a screen, not a door to a machine.
- **Nothing finds a machine.** There is no invitation, no QR, no list of
  the tailnet's computers and no `banda://` link. The door's one line
  already says who it is: `Banda on arc · <host key>`
  (`door_says`, `engine/src/serve.rs:445`).
- **The window that lets a device in hands it the machines** (`allow` and
  `hand`, `client/web/src/devices/asking.ts:43`), for a browser and a
  phone. A desktop takes no machine that way: its list is its own file.

## Decision

1. **One way in: a device asks at the door.** A desktop's window joins
   another machine as a browser does, with the `ask` frame and its own
   device key. Who says Allow is the only thing that differs:

   | Who allows | How | When |
   | --- | --- | --- |
   | the machine's console | `devices.add` with `here`; `banda devices allow <code>` | its own window; someone sits at it |
   | the Person's ssh login | `banda devices add --key …`, as today | ssh gets in, and nobody is there |
   | a device paired there | the card with the code, as today | any window that reaches it |
   | an invitation | decision 3 | the Person made one there |

   - ssh stays what ADR 0124, decision 7, left it: it installs Banda,
     starts an engine, allows by its login, and is a pipe. It is no longer
     the only way in for a desktop.
   - Main signs an `ask` only for a door the Person named in Add a
     machine, from Banda's own origin, as it signs a `hello` only for a
     machine it reaches.

2. **A machine in a device's list is a door or an ssh name, or both.** An
   entry of `hosts.toml` may hold `door`, an `https` address with no
   path, in place of `ssh`, or beside it.
   - With a door and no ssh, the route is `tailnet`, and what only ssh
     does is not offered there and says so: Install, Start and Stop.
   - The host key the machine proved is held to that entry, as today
     (`host-keys.json`), and a machine is told from another by its host
     key, never by the name or address it was added under (ADR 0124's
     "hosts by host key"; #835, #1826).
   - _Amended 2026-12-12 (#3045; Roma, "A. Сначала одно место" ("A. One place first"), 2026-12-11):_ a
     machine joined at its door, or through a relay by an invitation, is
     no `hosts.toml` entry: `network.hand` takes it with a door, a relay
     or both, and the engine keeps its roads with its host key in
     `handed.json`, and learns the other road from what the machine says
     once met. `hosts.toml` keeps the ssh settings the Person wrote.

3. **An invitation is a link to a door, with its host key and a secret
   for one use.** `https://<door>/#<host key>.<secret>`.
   - A machine makes one for the Person: `devices.invite`, from a window
     that is the Person there, and `banda devices invite` at its console.
     It lives five minutes and lets one device in, as an asking does, and
     the engine keeps it in memory only. A machine whose door is served
     nowhere makes none for another device, and says why.
   - A device that holds one asks with a proof of the secret, made over
     the door's nonce and the device's own key, so a pipe on the way can
     use it for no other device. The door pairs it with no second Allow.
   - The device holds the door to the host key the link says, from the
     first frame. That closes the first-use gap for whoever joins by a
     link.
   - It is one text for every client. Add a machine takes it pasted. A
     browser that opens it is at the door's page and joins. A phone reads
     it as a QR code, which is the same link drawn.
   - The device's record says it came in by an invitation, where one let
     in by a device names that device (`added_by`), and Settings → Devices
     shows it, with Remove.

4. **The engine may serve its own door on the tailnet, when the Person
   says so.** A key of `machine.toml`, off by default, the Person's alone
   to change: the engine then runs `tailscale serve` for its door and
   takes it down when the key goes. Settings → Machines shows it as one
   switch, "Reach this machine from your other devices", with the address
   it got, or why it got none: no Tailscale, not signed in, HTTPS off in
   the tailnet.

5. **What is near is a suggestion, never a trust.** A machine's engine
   lists the tailnet's computers whose door answers with Banda's line:
   each one's name, door and host key (`devices.nearby`, read only). Add a
   machine shows them above the ssh suggestions, and a click asks at that
   door (decision 1). A browser and a phone get the same list from the
   machine that serves them.

6. **Joined once, there from every device, and both ways.** The window
   that joins a machine does for it what Allow on every machine does for
   a device (ADR 0124, SE5): it lets the Person's other devices in there,
   and hands each the new door; and it lets the new machine's own window
   in on the machines it reaches, and hands it their doors.
   - A desktop takes the machines it is handed (`devices.machines` of its
     own machine) as a browser does, beside its `hosts.toml`.
   - A machine still vouches for no other: the window the Person holds
     does. A machine that did not answer is named, as today.
   - This is the stand-in for the Person key (ADR 0083, decision 6): once
     a signed list of members says who is the Person's, any device carries
     it to any machine, and nothing is left to hand. This ADR adds no
     debt book for a machine that was away: that is the Person key's work.
   - _Amended 2026-12-12 (#3045):_ the machines a desktop is handed are
     its engine's, with their roads (decision 2), and it reads them from
     `network.machines`, as a browser does.
   - _Amended 2026-12-16 (#3045; Roma, on a Question in the central Task:
     "64, and one more is refused in words"):_ a device is handed 64
     other machines at most. One more is refused in words, "remove one
     before you add another", and none it has is let go of unsaid. Before,
     past 16 the oldest went, which with main's own record gone would make
     Banda forget a machine for good with no word.

7. **Not now.**
   - A door on a local network with no tailnet. It needs `direct` TLS in
     the engine or a relay, which the backlog puts after SE7
     ([the backlog](../research/2026-11-13-backlog.md)).
   - Banda Cloud. When it comes it is one more pipe and one more place to
     find a door; the way in stays decision 1.
   - What an Agent may do to add a machine (#2082). Joining is the
     Person's gesture; that issue says how an Agent asks for it.

## Consequences

- **What it amends.**
  - ADR 0124, decision 6: a desktop pairs with another machine by asking
    at its door too, and by an invitation; its ssh login is one who
    allows.
  - ADR 0124, decision 4: the engine may run `tailscale serve` for its
    own door (decision 4 here); before, it only read it.
  - ADR 0081, decision 2, is carried out for "a code or a QR on the
    host".
- **For a Person who does not write code,** two machines with Tailscale
  join with no terminal: a switch on each, then a click on a name, or a
  link from one to the other, and an Allow.
- **The door's contract grows by one field and one method:** `ask` may
  carry the proof of an invitation, and `devices.invite` makes one. A
  door from before reads an `ask` without the field
  (`DeviceFrame::Ask`, `kernel/src/devices.rs:237`) and answers it as any
  asking, with a code, which the device then shows: nothing breaks, and
  the Person allows it as today.
- **A new right to hold.** An invitation lets a device in with no Allow.
  So only a caller that is the Person makes one, never an Agent's pass,
  as with every method of `devices` (`Right::Manage`,
  `kernel/src/access.rs:33`), and the check says so in a test of its own.
- **How it is checked.**
  - A Mac's window joins arc with no ssh login on arc, by a click on its
    name and an Allow on arc, and by a pasted link with no Allow.
  - A link used once lets no second device in, nor one after five
    minutes, nor a device another key asks for.
  - A door that proves another host key than the link's is refused before
    anything is asked.
  - After the join, the phone shows the new machine, and the new
    machine's window shows the Mac's.
  - No client branch on "this machine or another" is added (ADR 0106, law
    6).

## Roma's calls

1. **Does an invitation let a device in with no second Allow?** Yes
   (Roma, 2026-12-04). The Person made it at that machine, for five minutes
   and one device, and sent it themselves. With a second Allow it only
   saves typing an address.
2. **Does the engine run `tailscale serve` itself?** Yes, by the switch
   of decision 4 (Roma, 2026-12-04). Without it a Person must run a command in a
   terminal on each machine, which is what this ADR takes away. It is the
   first time Banda changes a setting of a program that is not its own.
3. **Does the join go both ways by itself (decision 6)?** Yes (Roma,
   2026-12-04). The other answer is that the Person adds each machine again from
   each window, as arc's `hosts.toml` and the Mac's are written apart
   today.

## The order

A slice each, its own PR, the plan in an issue:

1. The invitation in the engine: `devices.invite`, the proof on `ask`,
   `banda devices invite`. Tried with `banda call` and a browser.
2. A desktop asks: main signs an `ask`, `hosts.toml` takes `door`, Add a
   machine takes an address or a link. Its mock first.
3. A browser and a phone open a link and join; the QR code.
4. What is near: `devices.nearby`, and its rows in Add a machine.
5. The switch that serves the door.
6. Both ways: a desktop takes the machines it is handed.

## As built

- **The invitation in the engine (J1).** `devices.invite` makes a secret
  of 32 random bytes, kept in memory with who made it, eight at most at
  once (`platform/devices/engine/src/lib.rs`), and answers it with a link
  for each place the door is served, `https://<door>/#<host key>.<secret>`;
  where nothing serves the door it makes none, and says so. A device's
  `ask` carries `invited`: an HMAC-SHA-256 under that secret over the
  door's nonce and its own key (`invited_message`,
  `kernel/src/devices.rs`). The door answers `asked` and then `paired`,
  the frames it had, and the asking never shows in `devices.asking`. The
  device's record says `invited`, and `added_by` names the device whose
  session made the invitation, none for the console.
  - **One device, and that device again.** The invitation stays with the
    key it let in until its time is out: that device, asking again as
    where the door's word was lost on the way, is told the device it is
    already; another is refused, `forbidden`. One whose record was not
    kept uses nothing up.
  - **Removing the device that made an invitation takes the invitation
    back.**
  - The contract's client (`ask`, `sdk/contract/src/door.ts`) takes the
    invitation, holds the door to its host key before it asks, refuses
    one whose secret does not read, and makes the proof. `banda devices
invite` prints one.
  - The port's answer to an asking says why a device is not paired
    (`Asked::answer`), so a device hears the true reason.
  - Not yet: a browser or a phone that reads a link (J3), and Settings →
    Devices saying a device was invited.
- **A desktop asks at a door (J2).** Add a machine takes an `http` or
  `https` address with no path as a door, and with an invitation in its
  fragment as a link (`client/web/src/settings/join.ts`). Main reads the
  door's one line for the machine's name and host key (`Hosts.door`),
  and the page asks, as it is the page that comes in at that door after,
  from Banda's own origin: main signs its `ask`, and nothing else by that
  rule (`askBy`, `client/desktop/src/key.ts`): from `app://banda`, as a
  desktop, by this device's key. What the door proves in its challenge
  and its `paired` must be the key its line said, and the key a link
  names. Paired, the machine is written to `hosts.toml` with `door` and
  no `ssh` (`Hosts.join`), with what this device keeps of it beside the
  other doors (`host-doors.json`).
  - **Reached at its door alone.** Such a host has a go of its own
    (`keepAtDoor`, `client/desktop/src/hosts.ts`): live while its door
    answers, away when it does not, refused where this device keeps no
    pairing with it. Nothing there is started, stopped, tested or
    installed, and no port of it opens here: each says it needs its ssh
    address, which the row's Address takes.
  - **A door is under `ts.net`,** as the page's policy lets it connect
    (ADR 0124's "not yet" for other tailnets), or this machine's own
    loopback, for a try.
  - **Its build is its own engine's word.** No ssh says it, so the core
    takes it from the welcome (`KeptHosts`), and until then a row says
    nothing of its build.
  - **One machine is one host:** a host key another host proved is that
    machine, and is not joined a second time.
  - Not yet: the names of the tailnet's machines in Add (J4), and
    whatever lets the other devices in on the machine joined (J6).
- **The window shows an invitation (J3; Roma chose the mock's A on
  2026-12-06).** Settings → Devices has "Invite a device…" beside a
  machine's list where its door is served beyond it, and says why not
  where it is not. Its dialog (`client/web/src/devices/InviteDialog.tsx`)
  asks that machine for an invitation and shows it as a QR code
  (`QrCode.tsx`, drawn with `uqr`, dark on `paper` in every theme) and as
  its link. A browser that opens the link joins as #2242 built. The
  dialog looks every two seconds whether a new device that says it was
  invited came, and then lets it in on the other machines the window
  reaches, as Allow does (`spread`, `client/web/src/devices/asking.ts`),
  or there alone, as the Person picks. A device's row says it was
  invited, and by which device.
  - **The other machines are the open dialog's work.** Closed before the
    device came, it is on that machine alone, and asks at the others
    with a code.
- **What is near (J4; the look is the J2 mock's A).** `devices.nearby`
  asks `tailscale status` for the computers online of this tailnet, by
  its name, of the Person's own user or tagged: no exit node of a VPN's,
  none shared in, no one else's, 64 at most. It reads each one's door on
  this Banda's port (`served_port`: a Stable finds Stables) for its line
  (`door_line`), the name cleaned as a window cleans one, and answers the
  name, door and host key, but its own, one machine once. Add a machine
  shows them as chips, "On your tailnet", above the ssh config's, but
  one the window has, by the host key main says it proved or by its door;
  a click asks at that door, as one typed does. A browser and a phone,
  which add no machine, are offered none yet.
- **The engine serves its own door (J5).** `serve-door` in
  `machine.toml`, off by default and the Person's alone, as every key of
  that file. While it is on, the engine runs `tailscale serve --bg
  --https=<port> http://127.0.0.1:<door>` as it starts and as it turns on
  (`keep`, `platform/devices/engine/src/served.rs`), only on a port
  that is free or goes to its door already: a port that serves the
  Person's own is left as it is, and said. It keeps what it served in its
  state (`served-door.json`), and as the key goes off, at a start too,
  runs `tailscale serve --https=<port> off` only where that port still
  goes to its door, and asks again where that failed; a door the Person
  served by hand stays while the key is off. The port is the
  channel's: Banda's 443, Banda Dev's 8443, a build from a checkout's
  9443 (`served_port`, `engine/src/places.rs`), as Roma had served them
  by hand. `devices.serving` streams how it stands, one value
  (`Serving`): whether the key asks for it, whether Banda asks Tailscale
  now, where it is served, and why not, in the Person's words: Tailscale
  not there, not its operator on Linux, HTTPS off in the tailnet
  (Tailscale then waits for the Person, which is a refusal after 20 s),
  the port serving something else. What may pass by itself is asked
  again in five minutes. Settings → Machines has the switch, "Reach this
  machine from your other devices", for this machine and in each other
  machine's row, and shows that value: it asks nothing itself.
- **A machine joined lets the Person's devices in (J6, first half).**
  Once a machine Add a machine added answers, by its door or by ssh,
  the window lets in there each device paired on a machine it reaches
  and not there, as a phone, a browser or another machine's window; and
  that machine's own window, and nothing else of it, on each of the
  others that lacks it, as a device someone else paired there is not the
  Person's to spread; which is the Person's stays a guess until the
  Person key (`bringIn`, `client/web/src/devices/asking.ts`). Each so
  let in is handed, on every machine where it is paired, the others'
  doors, by the step Allow and an invitation take too (`pairOn`).
  `devices.hand` now keeps what a device was handed before: a machine
  handed again by its host key is as handed now, one not handed now
  stays, and past 16 the oldest go, in the engine (64 and refused in
  words since the amendment of 2026-12-16, decision 6). Between the other
  machines nothing changes: a device the Person let in on one alone
  stays so. Add's line says whom it let in, which machines did not
  answer, away ones too, and which refused, in their words. It is the
  window's work, from Settings' Add alone: closed before the machine
  answers, nothing is let in, and a machine added another way is not
  joined so.
- **A desktop takes the machines it is handed (J6, second half).** The
  main window follows `devices.machines` on its own machine's engine, as
  a browser does at its door, and hands them to main (`hostHand`), which
  reaches each at its door as the device it is there, as a machine
  joined at its door (`Hosts.hand`, `client/desktop/src/hosts.ts`): by
  the name its machine says, and one machine once, by its host key. They
  stand beside the hosts of `hosts.toml` and nothing of them is written
  to disk, its door and device kept in memory, its host key claimed in
  no file: it is handed again each run. The file wins: a handed machine
  the file names by its door, or by a host key one of its hosts proved,
  even later, is the file's, and a name the file takes is given to it
  anew. Only the file's hosts are the Person's to change or remove;
  added at its door, a handed machine becomes one.
