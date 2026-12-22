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
`relay.banda.so`, a browser that dials with iroh in WebAssembly, his
answers to this ADR's four questions, and his line of the same day
between what needs an account and what does not (#2569)._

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

Without an account Banda uses only what is the Person's own: SSH, a
tailnet, the local network. Whoever wants the convenience, machines found
and reached with no network set up, goes through the account and Banda
Cloud, and Banda's relay is part of Banda Cloud (Roma, 2026-12-09).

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

3. **The relay's URL is a setting of the machine, and Banda's relay is
   on while the machine is bound to an account.** `relay` in
   `machine.toml` names it; there is none by default. Binding the machine
   to a Banda account (ADR 0178, decision 3) writes
   `https://relay.banda.so` there and turns it on, with the directory's
   entry and the trust of the issuer: one gesture turns on all of Banda
   Cloud for a machine, and Unbind turns all three off. A machine that is
   not bound holds no connection to any relay of ours and depends on no
   service of ours.
   - On, the machine keeps one outbound connection to its relay and
     opens no port. An invitation made on a bound machine works the
     moment it is made, as the machine is already at its relay.
   - No lookup service: a client gets the relay's URL from the
     invitation or the directory, never from DNS, so nothing of n0's is in
     the path.
   - **A team's own relay works with no account** (Roma, 2026-12-09). A
     team may run the relay of `infra/relay/` itself and use it with no
     account, as its own infrastructure beside SSH and a tailnet: its URL
     in `relay`, set by an admin, its own list of keys, and invitation
     links that carry it. _Not chosen:_ self-hosting only whole, `auth`,
     relay and `api` together, with `relay` taking only the relay of the
     issuer the machine is bound to.

   _Amended 2026-12-09 by
   [ADR 0180](0180-banda-s-code-is-open-and-banda-cloud-is-banda-s-own-with-one-account.md),
   decision 4: `relay` stays a plain setting that takes any URL, but a
   team's own relay is no longer a path Banda offers or describes, here
   or in decisions 5 and 6. Banda's relay is the one Banda names._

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
     them (decision 6). On a desktop, main keeps it; the engine of its
     own machine holds it in memory only, while it dials for main,
     handed with each `network.dial`, never written or logged.
   - _Amended 2026-12-12 (#3045; Roma, "A. Сначала одно место" ("A. One place first"), 2026-12-11):_ the
     desktop's own engine makes the go, not main: it tries the tailnet's
     door first and the relay after it, proves the device there, and
     says the state (ADR 0164, decision 8, as amended). Main still keeps
     the device key and hands it with each go, held in memory only, as
     above, and the page opens the road the engine names.
   - _Extended 2026-12-22 by [ADR 0214](0214-an-invitation-lets-a-new-device-reach-a-machine-through-the-relay.md),
     decision 2: to pair by an invitation through Banda's relay before
     the account, the dialler's iroh key is the invitation's pass, also
     as it asks again for a lost answer._

5. **An invitation carries the key and the relay.** ADR 0152's link is
   `https://<door>/#<host key>.<secret>`; for a machine reached through a
   relay, its host is the relay: `https://relay.banda.so/#<host key>.<secret>`.
   Pasted in Add a machine, the desktop dials the same key at the same
   relay. What a browser opens from it is not decided here (below). This
   is the form the `server` track's P3-11 (a member invited to a team's
   machine) uses; that step decides who may make one.
   - **Through Banda's relay, the Person invited makes an account** (an
     e-mail and a code) before the relay lets their device in (decision
     6). A link with no account stays for a tailnet's door and SSH, and
     for a team's own relay (decision 3).

     _Extended 2026-12-22 by [ADR 0214](0214-an-invitation-lets-a-new-device-reach-a-machine-through-the-relay.md):
     before the account, an owner's invitation lets a new device of the
     owner in at Banda's relay for as long as it lasts. The link stays
     the same._

   - An invitation is one thing with two carriers: this link, which an
     admin hands over, and the Banda account, which brings it by e-mail.
     What it carries is the same in both: the machine's host key, its
     relay's URL, the secret, and the role it offers. The role is
     recorded and changed on the machine; the carrier only brings the
     offer. This ADR fixes the link; the account's ADR adds the other
     carrier and does not change what is carried.

6. **The relay is one container, ours and a team's alike**, from
   `infra/relay/`, with TLS (Let's Encrypt): TCP 443 and 80, UDP 7842.
   Banda's runs at `relay.banda.so` on a Hetzner VM.
   - It sees which keys talk to which, when, and how many bytes; it never
     sees what they say (QUIC with TLS end to end, keyed by the two
     endpoints).
   - A relay decides once, as an endpoint connects to it, by that
     endpoint's key and an optional token it sends; it cannot decide by
     whom the endpoint will dial. So it must know both ends: the machine
     and the device.
   - **Banda's lets in what the account knows**, by an access check of
     our own built on `iroh-relay`'s library (its stock HTTP hook is told
     only the key, not the token): a machine's host key the directory
     lists as bound (a list the relay fetches from `api` and keeps on its
     disk, so it works while `api` is down); a device that shows an
     account's token bound to its key (ADR 0178, decision 4), checked
     by the issuer's JWKS on the relay itself; and a device that shows a
     ticket its machine signed with its host key, which a paired device
     gets at the door and renews there, so a device already paired keeps
     reaching its machines while `auth` and `api` are down. `api` keeps
     no device's key.
   - Until the account is built, Banda's relay lets in a list of keys
     kept by hand, for our own machines.

     _Amended 2026-12-21 (#3041; Roma, "Сеть ручается" ("The network
     vouches")): the list by hand holds a first machine alone, and the
     network vouches for the rest._
     - A machine that names Banda's relay tells the relay's access check
       which keys its network's log holds now: its machines' host keys and
       its devices' keys, public ones, with no name. It proves its own
       host key as it does, and says them again as they change.
     - The check lets a key in while a first machine names it, or a
       machine let in so does, each by its latest word. So a machine or a
       phone paired into the network is on the relay with nothing done by
       hand, and one removed goes once the machines still in have said so.
     - A member's device is in no network's log, so it is never named. The
       relay stays for Roma's own network until the reviews before it
       opens outside are done (#3192).
     - _Amended 2026-12-22 (#5168; Roma, "Да, пускать через relay."
       ("Yes, let it in through the relay.")):_ a machine names the
       devices of its own members to the relay too, by their public keys
       alone, while they are paired there. They stay out of the network's
       log (ADR 0179, decision 15). Another machine of the network takes
       such a device for a stranger. The relay still serves Roma's own
       machines alone, now with their members.
     - The check keeps the last word of each machine on its disk, so a
       relay started again needs no machine to be awake. While the check
       does not answer, no new connection is let in; those held stay.
     - With the account, Bind takes the place of the list by hand.
     - _Amended 2026-12-21 (#4960; Roma, "Руками, приглашение следом"
       ("By hand, the invitation next")):_ until the invitation is built,
       the list by hand holds a new phone's key too, as a phone pairs
       through the relay alone.
     - _Extended 2026-12-22 by [ADR 0214](0214-an-invitation-lets-a-new-device-reach-a-machine-through-the-relay.md),
       decisions 3 to 5:_ a machine tells the relay its open invitations'
       passes too, in a list apart that no restart of the relay keeps.
   - A team's relay is the stock `iroh-relay` image with its own list of
     keys or hook, and works with no account (decision 3).

7. **Many machines on one computer need no front on this route.** Each
   engine has its own host key and endpoint on a port the system picks,
   so each is dialled by its key alone. P2-15's single address is needed
   only for the tailnet's HTTPS door, where a computer has one port 443;
   it is built if a team asks for the tailnet route.

8. **A tailnet stays a route.** A machine that serves its door on a
   tailnet keeps doing so (ADR 0152); main tries it first. Banda embeds
   no Tailscale.
   - _Amended 2026-12-12 (#3045):_ the engine tries it first, in its go
     (decision 4).

## What this ADR does not do

- The account, the directory of machines, the broker of a new device's
  pairing and push (ADR 0081, decisions 3, 6, 7 and 9): later slices of
  the track, each with its own decision. None of them changes the route:
  the account finds a machine's key and relay and brings an invitation,
  and a cloud token never opens an engine (ADR 0081, decision 3); the
  device still proves its key at the door, through the relay as on any
  route. Binding (ADR 0178) turns Banda's relay on and off with them
  (decision 3).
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
  stream (only `GET /` crossed); Banda's relay's own access check
  (tokens, tickets, the directory's list): the stock relay's allow list
  was tried, and a client's token reaching the check is `iroh-relay`'s
  own test (`test_relay_client_auth_token_forwarded`).
- The trap: the door drops its answer to a request whose writer
  half-closes first. An iroh stream that carries the door stays open both
  ways until the door is done.

## Consequences

- The engine's binary grows by iroh (the spike's stand-in is 22 MB in
  release with everything); the page by the WebAssembly module.
- The relay is a service Banda runs from the first slice, and the first
  of ADR 0081's services to cost money.
- Banda's relay is a small program of ours on `iroh-relay`'s library,
  not only n0's image, for its access check.
- The order of the track's slices: the engine answers at its host key;
  main dials; the invitation; the relay in `infra/`; the browser. Until
  the account is built they are tried on our own machines, with the
  relay's list of keys kept by hand; they reach other people with the
  account.
