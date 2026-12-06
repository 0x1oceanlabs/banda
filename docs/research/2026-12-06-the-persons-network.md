# The Person's network: one module for machines, devices and how they meet

2026-12-06. Research and a proposal, not a decision: Roma's calls come
first in the chat, then an ADR. Serves story 1 (every machine from every
device) and principles 5 (machines are peers) and 6 (Banda Cloud is
convenience, never required).

## Why

A hand test of ADR 0152 in Dev 2083 (arc, m1pro, a Pixel; #2166) found a
machine that comes back after Remove, a device removed on one machine
only (#2310), an invite dialog that takes the wrong device (#2309), and a
chip that hides with no word. Each is a symptom of one cause: the answer
to "which machines and devices are the Person's" is kept in many places
with different owners, and the page stitches them together.

## What there is (read at `5fd8ba87e`)

About 18,600 lines in four processes keep that answer:

| Record | Where | Writer |
|---|---|---|
| paired devices, each with the machines it was handed | `devices.json`, each engine | `devices.*` (`platform/devices/engine/src/lib.rs`) |
| guests for a move | `guests.json`, each engine | `devices.expect` |
| the machines a desktop reaches | `hosts.toml`, each desktop | main (`client/desktop/src/hosts.ts`, 3055 lines) |
| host keys proved, doors | `host-keys.json`, `host-doors.json` | main |
| the handed machines | main's memory | the page, from `devices.machines` |
| the CLI's machines | `cli.key`, `cli-hosts.json` | `engine/src/there.rs` |
| a browser's machines | IndexedDB | `client/web/src/boot/browser.ts` |
| shown hosts, names | memory, localStorage per window | `client/core/src/hosts.ts` |

- **Membership across machines is the page's work.** `bringIn`, `spread`,
  `pairOn` and `hand` (`client/web/src/devices/asking.ts`) call each live
  machine in turn with `Promise.allSettled`; nothing is atomic, a machine
  not reached now is never told, and it runs only while Settings is open.
- **No operation removes anything across the network.** Remove a machine
  edits one `hosts.toml`; `devices.hand` never drops an entry; Remove a
  device reaches only the machines this window has live.
- **Transport and membership are one service.** `hosts.ts` edits
  `hosts.toml`, pins keys, caches doors, runs ssh, installs, pairs over
  ssh on every go, merges handed lists and names hosts.
- **The same rule is written many times**: the door address (6 forms), the
  host key (regex and decode), the door's line (3 parsers), name cleaning
  (5), dedupe by host key (6), the signed frames (Rust and TS by hand).
- **Rights.** Every `devices.*` needs `Manage` on a machine-scoped module:
  an Agent is refused all of it. A paired phone acts as the owner, and
  `devices.hand` takes any device id, not only the caller's.
- **One Person is many owners.** Each engine mints its own `owner.json`;
  ADR 0081's one PersonId is not built.

## What binds

- **ADR 0083, decision 6, the Person key:** "a short chain that only grows:
  the members"; a host accepts a device only with an entry in it or a
  console code; "a host never vouches for another host"; "Banda Cloud
  never adds one". Not built; ADR 0152 calls its window's spreading "the
  stand-in".
- **ADR 0081:** Ed25519 per host and device, one PersonId, no account
  needed (d2); a cloud token never opens an engine (d3); routes are an
  ordered list, iroh for `direct`/`relay`, the host key is the address
  (d4); `auth.banda.so` on Better Auth as OIDC (d7); Cloud services are
  each self-hostable (d9, where the control plane runs is open); one VM
  per Person (d10).
- **ADR 0101:** no home host; a cloud host is "a peer that is up more".
- **ADR 0124:** one road, at the door, by the client's own key; routes
  `loopback`, `tailnet`, `ssh`, later `direct` and a relay.
- **ADR 0125:** an engine comes to another's door as a guest for a move.
- **ADR 0082, decision 15:** "hosts never talk to each other" (already
  bent by 0125).
- **ADR 0162:** an Agent's `Manage` stops at the machine's modules.

## How others do it

- **Tailscale's Tailnet Lock** ([kb](https://tailscale.com/kb/1226/tailnet-lock),
  [whitepaper](https://tailscale.com/kb/1230/tailnet-lock-whitepaper),
  [tka](https://pkg.go.dev/tailscale.com/tka)): a hash-linked log of signed
  updates (add key, remove key); a node accepts only keys a trusted key
  signed; the coordination server relays the log but cannot add a node;
  forks resolve deterministically, removals first.
- **Keybase** ([sigchain](https://book.keybase.io/docs/teams/sigchain),
  [provisioning](https://book.keybase.io/docs/crypto/key-exchange)), **Matrix
  cross-signing** ([docs](https://matrix.org/docs/older/e2ee-cross-signing/))
  and **Apple's iCloud Keychain circle**
  ([guide](https://support.apple.com/guide/security/sec0a319b35f/web)): a
  device already a member signs the new one in, over a shared one-time
  secret or a QR; a paper key or recovery code for when every device is
  lost; the server stores and relays, and cannot forge a member.
- **Syncthing** ([introducer](https://docs.syncthing.net/users/introducer.html)):
  pairwise trust with no shared, signed list; a removed device comes back
  through an introducer. That is Banda today.
- **Concurrent removal** ([Element, PaPoC '26](https://arxiv.org/html/2601.22963v1),
  [p2panda-auth](https://docs.rs/crate/p2panda-auth/0.7.1)): a plain CRDT
  set is wrong for revocation (a later add undoes a removal); "strong
  removal" and "a removed key never returns" are the simple safe rules.
- **iroh** ([1.0, 2026-06-15](https://iroh.computer/blog/v1),
  [discovery](https://docs.iroh.computer/concepts/discovery)): dial by an
  Ed25519 key over QUIC with hole punching and relays; discovery by signed
  DNS records or mDNS. The engine's host key can be its iroh address.
  iroh-docs is still 0.x and has no revoking of a writer: not a membership
  record, but its sync is a model.

## The proposal: one concept in three layers

**The Person's network** is the members (machines and devices), the log
that says who they are, and the routes by which they reach each other.
Banda Cloud is not a second system: it is one more member, one more
route and one more place to find a door, in the same three layers.

```
            identity          membership                 routes
machine     host key  ──►  the network's log  ◄──►  loopback · ssh · tailnet door
device      device key     (signed adds and           · direct TLS · iroh (later)
Person      Person key     removes, a copy on
            (later)        every machine)
Cloud       — (signs        a copy (mailbox),         iroh relay, discovery,
            nothing)        never a signer            push gateway, auth = find
```

### 1. Identity

- A machine is its host key, a device its device key, as today. The
  host key is also the machine's iroh address when iroh comes, so one key
  names a machine on every road.
- The network's id is the hash of its first entry. It becomes the one
  PersonId every engine knows (ADR 0081, d2), in place of each engine's
  own `owner.json`.

### 2. Membership: the network's log

- **One record:** a log of signed entries, a copy on every machine of the
  network. An entry is `{add | remove | rename | doors, subject key, role,
  name, parents, signer, signature}`; the members are the log folded.
  Entries form a small hash graph, not a line, since two machines may
  write while apart.
- **Who signs, now (Roma 2A):** every machine is a signer and vouches for
  the others; a device (a window, a browser, a phone) is a member that
  signs nothing. A device's gesture (Allow, Invite, Remove) is signed by
  the machine it is connected to, so a phone still acts as the Person.
- **Who signs, later (ADR 0083, d6):** one entry adds the Person key as a
  signer, and further entries take signing from the machines. The format,
  the sync and the rules do not change: the Person key is a step of this
  log, not another system. That is how 2A and 0083 meet.
- **Rules, small and deterministic:** an entry counts only if its signer
  was a signer at its parents; a removal wins over anything concurrent; a
  removed key never comes back (a machine joins again with a new key,
  which Banda makes for it); the last signer cannot be removed.
- **Sync:** whenever two members meet, by any route, they swap the heads
  of their logs and send what the other lacks. A machine that was away
  learns of a removal from the first member it meets. This is the one
  thing that goes between engines (it amends ADR 0082, d15, as 0125
  began to), and it needs nothing open but the door.
- **The door admits by the log.** `devices.json`, the handed lists, the
  guests of a move between the Person's own machines, IndexedDB's list
  and `hosts.toml`'s list all become views of it or go.
- **The ways in stay ADR 0152's,** each now ending in one signed `add`:
  asking at the door and Allow, an invitation, the console, an ssh login.
  Removing is one `remove`, from any member, on any device.

### 3. Routes: how a member is reached

- Each machine member carries its doors in the log (`doors` entries, kept
  current by the machine itself, as `served.rs` knows them). What only one
  device knows, an ssh alias of its `~/.ssh/config`, stays on that device
  as a route hint by host key.
- One route module per client (`client/core` for the page's connections,
  main for ssh and forwards) races the routes in order: loopback, tailnet
  door, ssh, later direct TLS and iroh. It decides live, away and which
  road, and nothing else: it keeps no list of its own.
- What is near (tailnet now; mDNS and Cloud later) stays a suggestion that
  ends in an asking.

### Banda Cloud in the same layers

| Layer | What Cloud adds | What it never does |
|---|---|---|
| identity | an account at `auth.banda.so` names which network is the Person's, to find it from a new device | sign anything, or stand for the Person |
| membership | a mailbox: a copy of the log, so a machine back from away learns of a removal with no other machine on; the way to carry an invitation to a phone | add or remove a member: a join through Cloud ends in an Allow on a member, or an invitation made by one |
| routes | iroh relays and discovery by host key, so a machine with no tailnet is reached; a push gateway | open an engine: the door's handshake runs over the relay as over any pipe |
| members | a cloud machine, one VM per Person, is a machine member "up more" | be special: it is a peer |

Self-hosting (principle 6) is the same pieces on the Person's own
machine: any member can be the mailbox, and an iroh relay is one binary.

## Where the code goes

- **The engine: one module `network`**, grown from `devices`: the log, the
  door's admission, the ways in, the sync, the doors, what is near and the
  served door. Its methods are the one door for the window, the CLI and
  an Agent: `network.members` (a stream), `network.invite`, `allow`,
  `refuse`, `remove`, `rename`, `nearby`, `serving`.
- **Main:** routes only (ssh, forwards, the door's socket), reading the
  members from its own engine. `hosts.toml` keeps only the ssh settings a
  Person wrote, by machine.
- **The page:** reads `network.members` and makes gestures; `bringIn`,
  `spread`, `pairOn`, `hand`, `keyed` and the handed lists go.
- **The contract:** the signed frames and the door's line written once in
  Rust and generated for TypeScript; one door-address rule, one host-key
  rule, one name rule.

## Slices, each to try in its end shape

1. **The log on one machine.** The engine writes its log from what
   `devices.json` and `owner.json` hold now; the door admits by it;
   `devices.*` answer from it. Nothing the Person sees changes.
2. **Two machines share it.** Sync over the door between members; Remove
   anywhere holds everywhere. Tried with the two-machines CI and by hand
   on arc and the Mac. Fixes #2310 and the machine that comes back.
3. **The window reads it.** The page and main read `network.members`;
   `hosts.toml` keeps ssh settings only; the handed lists and the page's
   stitching go. Fixes #2309 and the silent chip.
4. **Routes in one place,** and `banda network …` for the CLI and Agents.
5. **Cloud:** the iroh route by host key, the mailbox, finding a network
   by an account. Then the Person key as a step of the same log.

## Open calls for Roma

- The name of the thing: "network" (сеть) for the concept and the module?
- Can a removed machine come back with its old key, or does it join anew
  with a new one (simpler, safer)?
- Do Stable and Dev on one machine stay two networks, as today?
- Is a phone a member that can remove a machine, or only a device?
- Does `hosts.toml` stay as ssh settings only, or go into the engine?
