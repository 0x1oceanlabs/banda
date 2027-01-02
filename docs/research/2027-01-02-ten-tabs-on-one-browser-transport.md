# Ten tabs on one browser transport

Web P0, [#5928](https://github.com/0x1oceanlabs/banda/issues/5928),
2027-01-02. In the [previous trial](2026-12-31-two-browser-devices-and-a-relay-outage.md)
four tabs filled the machine's connection limit for one device.

**Ten tabs used one connection with ten separately authenticated
sessions.** Closing the first tab left the other nine reading on the
same transport with SharedWorker. With SharedWorker hidden, losing the
tab that held the link required a new connection.

## What ran

One Linux devbox, checkout `45c083f3b5`, Rust 1.100.1, iroh and iroh-relay
1.7.0, wasm-bindgen 0.2.130 and headless Chrome for Testing 156.0.8078.4.
Each run used a fresh profile and one disposable device. We kept the
previous temporary machine proof, [door](../../kernel/src/devices.rs)
comparison and ordinary [listener limits](../../platform/network/engine/src/relayed.rs).
We used loopback, an exception for the self-signed relay's public key
in the test browser and a CONNECT proxy to interrupt the route.

1. Pair by invitation, store the non-extractable Ed25519 key in IndexedDB
   and close the pairing page. Open ten pages from the same origin.
2. One worker loads Rust WASM and holds a single pending dial for this
   machine. Each page gets a separate bidirectional stream on the same
   iroh connection. The worker carries WebSocket frames. Each page uses
   its own [SDK](../../sdk/contract/src/door.ts) `AtDoor` and checks
   the welcome. A read checks a numbered `projects.list` result on the
   empty test kernel.
3. Use a MessagePort per tab with SharedWorker. In the fallback run
   hide SharedWorker in Chromium. A Web Lock chooses the tab hosting
   a dedicated worker. Tabs exchange test frames over BroadcastChannel
   with a tab ID. This assumes a trusted test origin. All listeners can
   see those messages, so the ID provides routing only.
4. Count accepted transports at the listener and matched sessions at
   the door. Check that the tabs report one worker instance, one endpoint
   and the paired device. Read independently from every tab.

## Observations

| Case | SharedWorker | Fallback |
| --- | --- | --- |
| First ten opens through first reads | 1 transport, 10 sessions, 249 ms | 1 transport, 10 sessions, 280 ms |
| Close the first tab | 9 streams remained. The replacement joined the same connection. | The remaining 9 reopened on one new transport. A replacement joined them. |
| Stop the worker with ten tabs open | All ten returned through one new worker and one fresh dial in 922 ms. | Only loss of the hosting tab was tried. |
| Cut the route for 2.3 seconds | All ten read again 1.76 s after restoration. | All ten read again after 1.80 s. |
| Keep the route down through timeout | All ten saw timeout after about 35 s. On restoration ten concurrent retries made one fresh dial and ten sessions read within 120 ms. | Untried |
| Remove the device | All ten observed transport closure for removal. | All ten observed the same closure. |

The fixture armed a heartbeat in the surviving tabs before calling
`self.close()` on the shared worker without ending the link, or closing
the hosting tab in the fallback run. For the long outage the
harness restored the route and triggered retries. An earlier run exposed
a race when one retry cleared the connection before another tab could
read its close reason. Each stream now observes its own connection's
end in the fixture. Only the matching old dial can be cleared.

One new dial can overlap a dead connection still counted by the machine.
These counts measure admissions. Repeated losses before the old places
are released remain untested.

## Size and memory

The WASM file alone was 5,196,165 bytes, 1,399,178 with `gzip -9`.
After ten first reads its linear memory was 3,342,336 bytes in both
runs. We summed Linux proportional set size (PSS) from `smaps_rollup`
for all 14 processes reported by Chromium at each sample.

| KiB | Ten blank test pages after pairing | Ten live sessions | Change |
| --- | ---: | ---: | ---: |
| SharedWorker | 284,674 | 347,153 | +62,479 |
| Fallback | 235,676 | 300,274 | +64,598 |

These are single samples including browser and page work. They cannot
establish memory savings against per-tab dials or predict battery use.
First opens were timed after page load and worker launch requests.
No shipping code or
protocol changed. Real Tasks, mobile suspension, a separate network,
physical iPhone and Android remain for [#5868](https://github.com/0x1oceanlabs/banda/issues/5868).
