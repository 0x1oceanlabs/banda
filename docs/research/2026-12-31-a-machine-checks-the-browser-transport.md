# A machine checks the browser's transport

Web P0, [#5880](https://github.com/0x1oceanlabs/banda/issues/5880),
2026-12-31. In the [two-key trial](2026-12-31-a-browser-with-two-keys.md)
the kernel welcomed the browser, yet the machine still timed out its
connection as a stranger's and kept the invitation pass.

**The machine could count fresh iroh endpoints as one paired device.**
When it checked a signature from that device on each connection, the
session outlived the stranger timer and the machine retired the pass.
Removing the device closed both of its live connections. Even a relay
that still admitted the device could no longer get it through.

## What ran

One Linux devbox, checkout `287113fcae`, Rust 1.100.1, iroh and iroh-relay
1.7.0, wasm-bindgen 0.2.130 and headless Chromium 156.0.8078.4. A
temporary test used `banda-network`'s test kernel, disposable keys and
an empty list of Projects. As before, the browser used WebCrypto,
IndexedDB, a small Rust WASM client and the [SDK](../../sdk/contract/src/door.ts).
The iroh connections used a self-signed test relay on loopback, with
direct IP transports off. The relay checked a separate, short-lived
device signature for the route as in the two-key trial.

1. Pair by invitation. Keep the existing protocol for pairing and for a
   control connection with a fresh transport key. Set the stranger timer
   to five seconds instead of 330, the handshake timeout to two seconds
   instead of five and the paired connection limit to two instead of four.
2. In a temporary version of the [listener](../../platform/network/engine/src/relayed.rs),
   accept a second ALPN, `p0/bound`. Count a new connection there as a
   stranger while waiting up to two seconds for proof. On its first
   bidirectional stream, answer a one-byte marker with 32 random bytes.
3. Have the browser's non-extractable Ed25519 device key sign five lines
   in order — `p0-machine/1`, the machine's public key, the endpoint ID,
   the device public key and the challenge. Verify against the machine's
   own key, the observed remote ID and the fresh challenge. Check the
   device against the machine's current list.
4. Move the connection under the verified device key for limits, stream
   accounting, invitation acknowledgement (`heard_in`) and the removal
   watcher. Open a WebSocket on a new stream. Keep the kernel's signed
   hello and welcome. Read `projects.list` to check the session.

## Observations from one run

| Case | Observed |
| --- | --- |
| Control and proved connection | Both read successfully. The control closed as unpaired 5.06 seconds from dial. The proved connection still read over a second later. |
| Wrong machine, endpoint, challenge or signing key | The machine refused all four proofs. The pass count in `Paired::vouches` stayed at one after the control and the refusals, then fell to zero on the first successful proved dial. |
| No proof, or a valid proof followed by a hello signed with the wrong key | The first connection timed out. The second received a signed `forbidden` from the kernel. |
| Restart Chromium with the same profile | The browser returned with the same device ID and public key, a different endpoint and no new invitation. It could still read after 30 seconds. |
| Two live endpoints for that device | A third was refused. After explicitly closing one, a replacement got in and read successfully. |
| Remove the device, then dial again | Both live transports closed with “this device was removed”. The relay deliberately retained the old listing and admitted a fresh dial. The machine refused it as “not paired”. |

Closing Chromium without explicitly closing the transport left the old
connection counted for about 30 seconds, consistent with the
[link's idle timeout](../../platform/link/src/lib.rs). The returning
browser took the second place. Another dial during that interval hit
the limit. Repeated restarts or several tabs could therefore delay a
return even when the device still holds its key.

## Before a protocol decision

The trial checked one paired device. A wrong signature failed, but the
listener and kernel still checked identities separately. Decide how each
session must match the device proved on its transport and try two distinct
paired devices. Also try concurrent tabs and interrupted reconnects with
the ordinary limits before changing ADRs 0177, 0214 or 0232.

The fixture was temporary. No shipping protocol changed. This did not
test a production relay, public network, full Banda Web build, real Tasks,
iPhone or Android. The [phone trial](https://github.com/0x1oceanlabs/banda/issues/5868)
remains open.
