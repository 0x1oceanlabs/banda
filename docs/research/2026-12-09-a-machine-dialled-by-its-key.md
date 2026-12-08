# A machine dialled by its key, through a relay

The spike of the `cloud` track (#2570, plan #2569), 2026-12-09. It answers
the four questions of ADR 0081, decision 4, and of the refactoring plan's
question 27: does an engine reach another network with no tailnet and no
open port; what a client with no UDP does; whether many machines on one
computer need a front (P2-15); what a company runs to have a relay of its
own. It serves principle 6 of `docs/what-we-build.md` (whatever Banda Cloud
does, a company can run itself) and the milestone "a machine is reached
with no tailnet".

Nothing here is built into Banda. The spike's code is outside the
repository and was not merged.

## What was run

- **iroh 1.6.0** and **iroh-relay 1.6.0** from crates.io (the latest on
  2026-12-09), Rust 1.99.1.
- **A stand-in for the engine** (`spike serve`): an iroh endpoint with its
  own Ed25519 key in a file, ALPN `banda/spike/door/0`. A stream that
  starts with `f` is forwarded, byte for byte, to the engine's real door on
  `127.0.0.1:22632` (Stable on arc). Others answer pings or send bulk data.
- **A stand-in for the desktop's main** (`spike dial <key>`): dials by key,
  times pings and a 200 MB read, or listens on a loopback port and forwards
  each TCP connection on a stream of its own (the socket main would hand
  the page).
- **A page in a browser** dialling by itself: the same dial built for
  `wasm32-unknown-unknown` (`iroh` with `default-features = false,
  features = ["tls-ring"]`, getrandom's `wasm_js` backend, wasm-bindgen
  0.2.130), loaded in the Chromium Banda pins (headless shell 156), driven
  over CDP.
- **Two networks.** The machine is **arc**, a laptop on a home network
  behind NAT (one public IPv4, IPv6 on the LAN). The client is **devbox**,
  a Hetzner server with a public address and a firewall that lets in only
  port 22. Both are on Roma's tailnet; the stand-ins were bound only to
  arc's LAN addresses (IPv4 and IPv6), so they offered no tailnet address
  and no path ran through it.
- **Our own relay**: `iroh-relay --dev` (plain HTTP on port 3340) on
  devbox. Its firewall is closed and the spike has no `sudo` there, so arc
  reached it over `ssh -L`, and devbox's client on loopback. The relay path
  was therefore arc ⇄ SSH ⇄ relay ⇄ client: a real relay in another
  network, carried over TCP as iroh carries it anyway, but not on a public
  port and without TLS.
- **The baseline**: the same door as it is reached today, by
  `tailscale serve` on `https://arc.<tailnet>.ts.net`, and the same stand-in
  dialled over the tailnet with relays off.

## What was measured

From devbox to arc, one run each (pings: 40 at 100 ms; read: 200 MB on one
stream).

| Path | Connected | Went direct after | RTT p50 | Read |
|---|---|---|---|---|
| By key alone, n0's relay and lookup | 55 ms on the relay | 0.15 s | 48 ms | 181 Mbit/s |
| Key + our relay's URL | 41 ms on the relay | 0.15 s | 44 ms | 197 Mbit/s |
| Our relay only (no IP transport) | 41 ms | never | 37 ms | 217 Mbit/s (100 MB) |
| n0's public relay only | 44 ms | never | 38 ms | **1.0 Mbit/s** (5 MB in 40 s) |
| Tailnet, iroh with relays off (baseline) | 40 ms | at once | 37 ms | 232 Mbit/s |

The door itself, `GET /` (it answers `Banda on arc · <host key>`), timed
with curl from devbox, 20 times each:

| Route to the door | p50 |
|---|---|
| Tailnet, `tailscale serve` HTTPS, a new connection each time (today) | 124 ms |
| iroh, a connection held by the dialler, direct | 45 ms |
| iroh, a connection held by the dialler, our relay only | 38 ms |
| iroh, cold: a new endpoint, dial by key, `GET` (3 runs) | 343–353 ms |
| A browser page, iroh in WebAssembly, a new endpoint each time, our relay | 300–325 ms |
| The same page through n0's relay | 312–380 ms |

The page's runs went arc → devbox → arc twice over (the page and the
machine were both on arc), a relay RTT of about 77 ms.

On one machine (both ends on arc) the first packet went by n0's relay in
171 ms and the path was on the LAN 0.1 s later, at 1.7 Gbit/s.

## What it answers

**1. Another network, no tailnet, no open port: yes.** The machine opens
nothing; it keeps one outbound connection to its relay. In every run that
allowed it the path left the relay within 0.15 s: hole punching worked
between a home NAT and a server behind a stateful firewall, over IPv4 and
IPv6. The relay alone is fast when it is ours (217 Mbit/s, lower RTT than
the direct path here, which took a longer IPv6 route); n0's public relay
holds a connection to about 1 Mbit/s, so it is for trying only, as n0
says. A held iroh connection makes a request to the door three times
quicker than today's tailnet door, which opens TCP and TLS each time.
Not tried: a symmetric NAT or a carrier-grade NAT (a phone's mobile
network), where the relay may carry everything; that is the case the
relay's own speed is for.

**2. A client with no UDP: the page dials by itself, through the relay.**
iroh builds for the browser, and a page in Chromium dialled arc's door by
its key through our relay and through n0's, and got the door's answer. In a
browser every byte goes through the relay (a page has no UDP), so the
relay is always in the path of a browser and of a WebView: the relay's
throughput above is what such a client gets. The module is 5.1 MB, 1.5 MB
gzipped, which a page loads once. The other road, main or the phone's
shell dialling and handing the page a loopback socket, also works: the
spike's `--listen` is exactly that, and curl reached the door through it.
An SNI edge that passes TLS unopened was not tried: it needs a public
name, a wildcard DNS record and a certificate on each machine, and
with the page able to dial, it is not needed for a browser.

One trap found: the door drops its answer to a request whose writer
half-closes first. A stream carrying the door must stay open both ways
until the door is done.

**3. Many machines on one computer: no front for this route.** Three
stand-ins ran on arc at once, each with its own key and a UDP port the
system chose, and each was dialled by its key alone. With iroh the address
is the key, so a second engine on the computer needs no port of its own
that an invitation names, and nothing in front. P2-15's front is needed
only for the tailnet's HTTPS door, where a computer has one port 443.

**4. A relay of one's own: one binary or container.** `iroh-relay` (or the
image `n0computer/iroh-relay`) with a short TOML: HTTPS on TCP 443, TCP 80
for Let's Encrypt, UDP 7842 for QUIC address discovery, a hostname, and
`access` to say who may use it (everyone, an allow or a deny list of
endpoint keys, or an HTTP hook asked for each endpoint that connects, with
a bearer token). It keeps no state.
The spike ran it with `--dev` only; TLS, the hook and a public port were
not tried.

## What it changes in the door's contract

- **The machine's address is its host key.** The host key is Ed25519,
  32 bytes (`platform/network/engine/src/lib.rs:75`), the same kind of key
  an iroh endpoint is, so the engine's iroh endpoint can use it and the
  key an invitation carries is the address to dial. ADR 0081, decision 4
  says so already.
- **An invitation carries the key and the relay's URL.** With both, no
  lookup service is needed: the spike dialled our relay with no DNS. Dial
  by key alone used n0's DNS/pkarr lookup; a company's own lookup is
  `iroh-dns-server`, later and only if a machine moves its relay.
- **The door's handshake does not change.** The stream carries the same
  bytes the door's socket does; the device key signs the door's challenge
  inside it, as today. The dialler's iroh key can be a throwaway: the
  device is proved by the handshake, not by the transport. But a relay
  that lets in only a company's endpoints sees only iroh keys: if it must
  know the devices, the dialler's iroh key is the device key, or the
  hook asks the machines.
- **Who dials:** the desktop's main (native iroh, a loopback socket for the
  page, as `routes.ts` forwards SSH today); a page in a browser, itself,
  with iroh in WebAssembly; the phone either way, the page in its WebView
  with WebAssembly, or the shell with iroh's Swift and Kotlin bindings
  (`iroh-ffi`, which follow iroh 1.0). Where the device key lives does not
  change: main, the browser's IndexedDB, the phone's keystore.

## Limits

- One pair of networks, one run each, and the client's side was a server
  with a public address: the easy case for hole punching.
- Our relay was not on a public port, had no TLS and was reached over SSH.
- Only `GET /` crossed to the real door, not the device's WebSocket
  handshake (the stream is byte for byte, but that was not run).
- Safari, a phone's WebView, a Mac and a mobile network were not tried.

## Sources

- iroh 1.6.0 and iroh-relay 1.6.0 sources on crates.io; examples
  `transfer.rs` and `echo.rs`; `iroh-relay/src/main.rs` for the config.
- <https://docs.iroh.computer/languages/wasm-browser>,
  <https://docs.iroh.computer/configuring-networks>,
  <https://docs.iroh.computer/iroh-services/relays/self-hosted>,
  <https://docs.iroh.computer/iroh-services/relays/shared> (n0's shared
  relays, $19 a month, 5 MB/s per connection),
  <https://docs.iroh.computer/concepts/discovery>,
  <https://github.com/n0-computer/iroh-ffi>, read 2026-12-09.
- [Banda Cloud research](2026-11-06-banda-cloud.md), ADR 0081, the
  [refactoring plan](2026-12-07-deep-refactor-plan.md) §5.5, §5.6 and
  question 27.
