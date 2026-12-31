# A browser returning through the relay

Web P0, [#5867](https://github.com/0x1oceanlabs/banda/issues/5867),
2026-12-31. This tests the question in [ADR 0232, decision 3](../adr/0232-banda-web-installs-and-updates-without-an-app-store.md).
The [earlier trial](2026-12-09-a-machine-dialled-by-its-key.md) got a GET
through. Can a browser come back after its invitation expires?

**The browser kept its key. The relay refused the returning dial.**
The two ends were checking different public keys. A repeat with a known
test key at both ends succeeded. No private device key was exported.

## What has to agree

- The [browser](../../client/web/src/boot/browser.ts) makes an Ed25519
  key pair with WebCrypto, keeps it in IndexedDB and signs with the
  non-extractable private key (ADR 0124, decision 5).
- For the first dial the [link](../../platform/link/src/lib.rs) uses
  `pass_seed` from the invitation. Afterwards the relay must see the
  device's public key as the iroh endpoint ID (ADR 0177, decision 4,
  and ADR 0214). The machine still authenticates the device at its door.
- In the locked iroh 1.7.0 source, `src/endpoint.rs`,
  `Builder::secret_key` takes a concrete `SecretKey` and `bind` generates
  one if omitted. In iroh-base 1.7.0, `src/key.rs`, this wraps a
  `SigningKey`. The native link calls `SecretKey::from_bytes` with a
  32-byte seed. A WebCrypto signing handle cannot be passed to that
  constructor. Generating a fresh endpoint does not bind it to the
  device, even when the browser can still sign.

## What ran

One Linux machine, devbox, checkout `bfb27de3ce`, Rust 1.100.1.
`cargo check --locked -p banda-link --target wasm32-unknown-unknown`
failed in mio 1.2.4. The workspace enables Tokio's native networking.
A browser build needs a different feature set independently of the key
question.

An isolated probe outside the shipped code used iroh and iroh-relay
1.7.0, wasm-bindgen 0.2.130 and the pinned Chromium headless shell
156.0.8078.4. To repeat the comparison, use a fresh profile for each row.

1. Build a minimal WASM dial with iroh defaults off, `tls-ring`, the
   WebAssembly randomness backends and `presets::Minimal`. On loopback
   run iroh's test relay and a native `banda_link::endpoint` with IP
   transports cleared. Use the test relay's self-signed certificate only
   in that fixture. Load the static probe from a separate loopback HTTP
   origin. Keep that origin and the profile across both launches.
2. Generate and store a key pair as the browser does. Sign a fresh
   challenge and verify it locally on each launch. Compare the public
   bytes. Close Chromium completely between launches.
3. For the restricted cases use `run_relay_server_with_access` and
   compare `ClientRequest::endpoint_id()` with the list, as in the
   [network tests](../../platform/network/engine/src/dialled.rs).
   Always admit the machine. Admit the test invitation pass derived by
   the link's `pass_seed` for the first probe and withdraw it after the
   first exchange. Compare the second dial with the listed public key.
   Read the relay decision separately from the browser timeout.

| Test relay | First dial | After restarting Chromium |
| --- | --- | --- |
| Open, fresh endpoint both times | Reply | Reply, new endpoint ID |
| Test pass then a known synthetic endpoint, its key listed | Reply | Reply with that endpoint |
| Test pass then a fresh endpoint, WebCrypto device key listed | Reply | Relay denied the different ID, browser timed out at the probe's four-second limit |

The WebCrypto public key stayed the same across each restart and both
signatures verified. The positive control used a separate fixed test
seed. It proves the list and the return path worked. It would not meet
the browser key requirement.

## Cost and limits

The restricted probe's WASM was 2,927,049 bytes, 1,062,222 with
`gzip -9`, excluding JavaScript. One successful first dial took 42 ms
to import and initialise the module and 155 ms from dial to reply.
Linear memory after that reply was 1,900,544 bytes. These are single
loopback observations of a small release build at `opt-level = "s"`.
They say nothing about phone memory, Internet latency or full app start.

Only two bytes each way crossed an iroh stream with Banda's ALPN.
No Banda door WebSocket handshake, real invitation, engine session,
Tasks, public relay, revocation or phone was tested.

The probe rules out using the current seed constructor unchanged.
It does not settle a new identity contract. [#5868](https://github.com/0x1oceanlabs/banda/issues/5868)
keeps the return to a real machine on iPhone and Android open.
