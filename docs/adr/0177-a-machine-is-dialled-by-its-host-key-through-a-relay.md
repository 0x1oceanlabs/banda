---
status: accepted
date: 2026-12-09
---

# A machine is dialled by its host key, through a relay

_It serves [what we build](../what-we-build.md), principle 6 (whatever
Banda Cloud does, a team can run itself), and the `cloud` track's
milestone: a laptop on another network opens a machine by an invitation
alone (#2569). It makes ADR 0081's decision 4 exact for the `direct` and
`relay` routes, with what the spike showed
([research](../research/2026-12-09-a-machine-dialled-by-its-key.md),
#2570) and what Roma chose on 2026-12-09: our own relay first, at
`relay.banda.so`, a browser that dials with iroh in WebAssembly, and
his answers to this ADR's four questions (#2569, the last comment)._

## Context

Today a machine on another network is reached through Roma's tailnet:
the engine serves its door there with `tailscale serve` (ADR 0152), and
the desktop's main falls back to an SSH forward (`client/desktop/src/routes.ts`).
A team of people who are no developers has no tailnet. ADR 0081 chose
iroh for the `direct` and `relay` routes and left open how a browser
reaches a machine; the refactoring plan's question 27 and P2-15 waited on
the same spike.

The spike reached arc's real door from Hetzner with no tailnet and no open
port: direct after 0.15 s in every run that allowed it, 217 Mbit/s through
a relay of our own, and a held connection answered the door in 45 ms
against 124 ms on the tailnet. A page in Chromium dialled the door by
itself through the relay.

We build for a team of up to ten people: few settings, and where a
behaviour could go two ways, a setting with a sensible default. Audit,
SSO and limits wait.

## Decision

1. **A machine's address is its host key.** The engine's iroh endpoint
   takes the host key (`host.key`, Ed25519, the network module's) as its
   secret, so the key an invitation and the network's log already carry
   is what a client dials. The door speaks one ALPN, `banda/door/1`.

2. **The transport is a port of the door, and the door does not know
   which one it is on.** A pipe is a byte stream both ways; the door's
   router (`engine/src/serve.rs`) is served on each listener the engine
   has: the loopback port as today, and the iroh endpoint, each iroh
   stream as one connection. The door's handshake, the device key, the
   invitation's proof and the refusal of the owner's secret from a
   network do not change (refactoring plan §8). What the door may know
   is only that a pipe is not loopback, as it knows it today.
   - The port is the listener's trait in the kernel, beside the Devices
     port (`kernel/src/devices.rs`): what yields pipes. It names no
     transport.
   - The iroh adapter lives in the network module's engine crate
     (`platform/network/engine`), the one part that depends on `iroh`:
     it holds the host key, which never leaves it, and it already owns
     the other way in, the tailnet's serving (`served.rs`). The same
     adapter dials, for the engine's reach of another machine
     (`engine/src/reach.rs`) and for a device (decision 4). A check in
     `kernel/tests/architecture.rs` holds that no other crate names
     `iroh`.

3. **The relay's URL is a setting of the machine, and the relay is off
   until the Person first needs it** (Roma, 2026-12-09). `relay` in
   `machine.toml` is the address, `https://relay.banda.so` by default; a
   team sets its own. A machine holds no connection to it until one of
   two gestures of its Person: an invitation made on it, or a machine of
   another network added. Then the engine turns it on by itself, writes
   `relay-on = true` in `machine.toml`, and the window says the machine
   is now reachable through its relay.
   - It stays on until the Person turns it off in Settings; no timer
     turns it off. Off, the machine is reached only on loopback, its
     tailnet or SSH, and an invitation that names the relay no longer
     opens it.
   - The invitation works the moment it is made: `network.invite` turns
     the relay on and answers the link only once the machine is online
     at its relay (0.25 s against our relay in the spike), and says so if
     the relay cannot be reached.
   - On, the machine keeps one outbound connection to its relay and
     opens no port. No lookup service: a client gets the relay's URL from
     the invitation or the network's log, never from DNS, so nothing of
     n0's is in the path.

4. **Who dials.**
   - **The desktop's main** asks its own engine for a loopback port that
     carries the door of a host key (`network.dial`), and the page uses
     it as it uses an SSH forward today. It is a route, `relay`, in
     main's list beside `local`, the tailnet's door and `ssh`, tried
     after the tailnet's door and before SSH. iroh takes the direct path
     itself when there is one; `direct` is not a route of its own.
   - **A page in a browser** dials itself, with iroh built for
     WebAssembly, always through the relay (a page has no UDP). The
     module is the page's, as `@banda/web` builds it, about 1.5 MB
     gzipped, loaded once.
   - **The phone** comes later, with the `phone` track: its page dials in
     its WebView as a browser's does, or its shell with iroh's Swift and
     Kotlin bindings.
   - Where the device's key lives does not change: main, the browser's
     IndexedDB, the phone's keystore. The dialler's iroh key is the
     device key, so a relay that lets in only a team's devices can know
     them (decision 6).

5. **An invitation carries the key and the relay.** ADR 0152's link is
   `https://<door>/#<host key>.<secret>`; for a machine with no door
   served, its host is the relay: `https://relay.banda.so/#<host key>.<secret>`.
   Pasted in Add a machine, the desktop dials the same key at the same
   relay. What a browser opens from it is not decided here (below). This is the form the `server` track's P3-11 (a member invited
   to a team's machine) uses; that step decides who may make one.
   - An invitation is one thing with two carriers: this link, which an
     admin hands over with no service of ours, and, later, the Banda
     account, which brings it by e-mail. What it carries is the same in
     both: the machine's host key, its relay's URL, the secret, and the
     role it offers. The role is recorded and changed on the machine; the
     carrier only brings the offer. This ADR fixes the link; the account's
     ADR adds the other carrier and does not change what is carried.

6. **The relay is one container, ours and a team's alike.** `iroh-relay`
   with TLS (Let's Encrypt), from `infra/relay/`: TCP 443 and 80, UDP
   7842, no state. Banda's runs at `relay.banda.so` on a Hetzner VM; a
   team runs the same image on its own name.
   - It sees which keys talk to which, when, and how many bytes; it never
     sees what they say (QUIC with TLS end to end, keyed by the two
     endpoints).
   - Whom it lets in is its `access`: Banda's lets everyone in, with a
     limit of bytes per client (Roma, 2026-12-09); a team's may list its
     machines' and devices' keys, or ask a hook of its own.
   - We watch Banda's relay's traffic, and close it with a list once the
     account is there (ADR 0081, decision 7).

7. **Many machines on one computer need no front on this route.** Each
   engine has its own host key and endpoint on a port the system picks,
   so each is dialled by its key alone. P2-15's single address is needed
   only for the tailnet's HTTPS door, where a computer has one port 443;
   it is built if a team asks for the tailnet route.

8. **A tailnet stays a route.** A machine that serves its door on a
   tailnet keeps doing so (ADR 0152); main tries it first. Banda embeds
   no Tailscale.

## What this ADR does not do

- The account, the directory of machines, the broker of a new device's
  pairing and push (ADR 0081, decisions 3, 6, 7 and 9): later slices of
  the track, each with its own decision. None of them changes the route:
  the account finds a machine's key and relay and brings an invitation,
  and a cloud token never opens an engine (ADR 0081, decision 3); the
  device still proves its key at the door, through the relay as on any
  route.
- **What a browser opens from an invitation**: decided before the
  browser's slice (slice 5 of #2569), between two candidates: a small
  loader from the relay's host that dials the machine and loads the
  machine's own page through the door, so the page is always the
  machine's version (ADR 0081, decision 8); or the whole page from a host
  of ours. Either way, whoever serves a page that reads an invitation's
  secret is a party the browser trusts: "the relay never reads" holds
  for the desktop and the phone, which carry their own code, but for a
  browser only as far as the page's host is trusted. Slice 5 starts
  from that.
- An SNI edge that passes TLS unopened: not needed, as a page dials.
- Its own DNS lookup service (`iroh-dns-server`): only if a machine's
  relay must change without a new invitation.

## Not tried, and one trap

- Not tried: a relay on a public port with TLS; a mobile network or a
  carrier-grade NAT, where the relay may carry everything; a Mac; Safari
  and a phone's WebView; the device's WebSocket handshake over an iroh
  stream (only `GET /` crossed); turning the relay on at the first
  invitation.
- The trap: the door drops its answer to a request whose writer
  half-closes first. An iroh stream that carries the door stays open both
  ways until the door is done.

## Consequences

- The engine's binary grows by iroh (the spike's stand-in is 22 MB in
  release with everything); the page by the WebAssembly module.
- The relay is a service Banda runs from the first slice, and the first
  of ADR 0081's services to cost money.
- The order of the track's slices: the engine answers at its host key;
  main dials; the invitation; the relay in `infra/`; the browser.
