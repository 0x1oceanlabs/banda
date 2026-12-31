# A browser with two keys

Web P0, [#5871](https://github.com/0x1oceanlabs/banda/issues/5871),
2026-12-31. The [first trial](2026-12-31-a-browser-returning-through-the-relay.md)
found that the browser could still sign after a restart, but iroh showed
the relay a different public key. Roma asked to try a separate transport
key before deciding whether to amend [ADR 0232](../adr/0232-banda-web-installs-and-updates-without-an-app-store.md).

**Chromium paired once and came back after the invitation expired.**
It proved the same device at Banda's door over a fresh iroh endpoint.
Removing that device ended the session. One limit matters before this
can ship. The machine still counts the transport as a stranger and
closes it on a timer even after the door welcomed the device.

## What ran

One devbox, Linux, checkout `ae30f411cd`, Rust 1.100.1, iroh and
iroh-relay 1.7.0, wasm-bindgen 0.2.130, pinned headless Chromium
156.0.8078.4. The temporary fixture used loopback, an HTTP origin for
the static files and iroh's self-signed test relay. No public service,
account, real Project or personal key was involved.

1. In a temporary test of `banda-network`, use its `tests::kernel` with
   a fresh `Paired`, the [kernel's WebSocket door](../../kernel/src/devices.rs)
   and the [network listener](../../platform/network/engine/src/relayed.rs)
   with IP transports cleared on the endpoint. Give the door eight
   seconds for strangers in place of its usual 330. Use
   `run_relay_server_with_access` with a test check reading
   [the machine's current list](../../platform/network/engine/src/vouched.rs)
   directly from `Paired::vouches`. This omits the delay of publishing
   changes to a separate relay.
2. In a minimal WASM client use `presets::Minimal`, `tls-ring`, relay
   protocol v3, Banda's ALPN and a WebSocket on a bidirectional stream.
   Pair through the invitation pass as in ADR 0214. Use the actual
   [contract client](../../sdk/contract/src/door.ts) for `ask` and
   `AtDoor`. Keep the non-extractable Ed25519 device key in IndexedDB
   and the device ID in the profile. Use the key for the device's
   signatures throughout. No private device key crossed into WASM.
3. For each regular dial generate a fresh iroh key in WASM. Sign a
   test-only message with the device key. The lines were a purpose tag
   (`p0-two-keys/1`), the relay URL, the device public key, the endpoint
   ID and an expiry in Unix milliseconds. Send the device public key,
   expiry and signature in `RelayMap::with_auth_token`. The test relay
   reconstructs the message from its own URL and the endpoint ID proved
   to iroh. It requires a listed device, a valid signature and a future
   expiry at most 30 seconds away. This check grants a route only.
4. Verify the signed welcome and read `projects.list`. Close Chromium
   and restart it with the same profile and origin. Before the new
   dial, move the invitation deadline into the past in the fixture and
   assert the machine lists no pass. Compare both public keys and the
   device ID across starts.

## Results

| Case | Observed |
| --- | --- |
| First regular dial and restart | Same device key and ID, different transport IDs. Both sessions verified the welcome and read an empty list of Projects. |
| Binding signed for another endpoint or another relay, or signed by another key | The relay refused all three. The test matched each refusal to the attempted endpoint ID. |
| Correct relay binding, wrong key signing the door's hello | The relay admitted the connection. The door returned a signed `forbidden`. |
| Binding expires after 1.5 seconds | A read on the open session still worked after expiry. Reconnecting with the same endpoint and expired binding was refused. |
| Remove the paired device while its binding is valid | The session got a verified, signed `revoked`. The relay refused both the still-current binding on its endpoint and a fresh binding from the removed device. |
| Keep a welcomed session open | The socket reported connection loss about 8.14 seconds from dial with the eight-second stranger limit. |

One run took 87 ms and 163 ms respectively from regular dial through
the first read, excluding page load and binding creation. The WASM
alone was 5,162,009 bytes, 1,390,852 with `gzip -9`. These are fixture
measurements. The build includes WebSocket support absent in the first
trial. Neither timing predicts a phone on a mobile network.

## What remains undecided

- The relay checks admission when connecting. Expiry does not close an
  open pipe. The test establishes session revocation at the door and
  refusal on subsequent dials. It does not show that removing a device
  tears down every underlying transport or that a relay with stale
  membership refuses it immediately.
- `relayed::answer` calls `dials_as` with the transport ID. A new endpoint
  stays in the limited stranger pool. The kernel authenticates a session
  separately. A device's own dial normally calls `heard_in` to retire the
  invitation pass. The pass was still listed after the first successful
  read here. Both behaviours need a machine-side decision.
- Before changing ADR 0177 (4, 6), ADR 0214 (2, 3) or ADR 0232 (3),
  test how the machine can verify which transport belongs to a paired
  device, account for it under that device's limits, retire the pass
  and close its connections on removal. The relay's word alone cannot
  establish that link. Renewal, concurrent tabs and clock differences
  also remain open.

The fixture was outside the shipped code. No production relay, complete
Banda Web build, Agents, Tasks, public network, iPhone or Android was
tested. [#5868](https://github.com/0x1oceanlabs/banda/issues/5868)
remains open.
