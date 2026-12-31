# Two browser devices and a relay outage

Web P0, [#5882](https://github.com/0x1oceanlabs/banda/issues/5882),
2026-12-31. The [previous trial](2026-12-31-a-machine-checks-the-browser-transport.md)
checked one device. This time two Chromium profiles paired separately
with one machine. Each tab opened its own iroh connection.

**Four tabs can use up a device's room to reconnect.** When the route
came back after 22.5 seconds, a fresh dial from the full device failed.
The other device could already read. Once the old connections timed out,
both devices could return without another invitation.

## What ran

Linux devbox, checkout `a83e24f8a5`, Rust 1.100.1, iroh and iroh-relay
1.7.0, wasm-bindgen 0.2.130 and headless Chromium 156.0.8078.4. We used
the previous loopback fixture with the ordinary [listener limits](../../platform/network/engine/src/relayed.rs)
(`Bounds::DOOR`, four connections per paired device). The temporary
browser still used a 20-second relay token, a fresh transport key per
dial and a non-extractable device key per profile. A read means a
successful `projects.list` on the empty test kernel.

- Carry the device key verified by the listener on each pipe. Serve
  with [the engine's connect info](../../engine/src/serve.rs) so that
  [the door](../../kernel/src/devices.rs) gets the key through `Knock`.
  In the fixture only, after the usual `hello` checks and before welcome,
  require that key to match the admitted device's public key. Pair by
  invitation with `ask` as before.
- Put a local CONNECT proxy between Chromium and the test relay. This
  preserves the relay URL that iroh v3 checks. Cut active tunnels and
  refuse new ones for each outage. Leave the machine online and all
  tabs running. Direct IP transports were off.

## Results

In both runs A and B paired with different IDs and keys. Each read on
its own connection. On a separate connection proved by A, B answered
the door's challenge with its own valid `hello`. We repeated this in reverse.
Both reached the new comparison and received a signed `forbidden`.

Four tabs of A read through four distinct endpoints. A fifth dial hit
the limit. B could still read from two tabs. We closed B's second connection
explicitly, leaving four on A and one on B for the following tests.

| Interruption | Observed |
| --- | --- |
| Cut for 2.3 seconds in each run | All five existing sessions read again within 1.85 seconds of restoring the route. No new application dial was needed. |
| Keep the route down until all five time out, first run | The last timeout came about 35 seconds after the cut. After another 1.5 seconds the listener had released all five places. We restored the route and dialled from each tab. All five read on fresh endpoints within 166 ms of dialling. |
| Restore after 22.5 seconds instead, second run | A fresh dial from A hit the limit at 22.59 seconds. B read on a new connection at 22.72 seconds. By 24.6 seconds the relay had logged two refusals for expired tokens. The last old connection timed out around 35 seconds. After the same 1.5-second wait, fresh dials from all five tabs read within 195 ms. |

Finally we removed A. All four of A's new connections closed. The test
relay deliberately kept A on its list for a fresh dial, which the
machine refused. B still read, including on its early return in run two.

## What to check before deciding

- The fixture used the key on every `hello` pipe for this comparison.
  A shared door would need to distinguish a verified device binding
  from a key carried only for accounting, and cover other routes and
  pairing separately. The trial establishes no such general rule.
- Try one transport shared by tabs with separate sessions, and measure
  recovery when the tab holding it goes away. Test token renewal and
  retry timing together. Here the harness initiated fresh dials after
  timeouts. The figures describe two local runs, not a reconnect policy.

No shipping code or ADR changed. This did not exercise a production
relay, real network changes, background suspension, a full Web build,
real Tasks or phones. [#5868](https://github.com/0x1oceanlabs/banda/issues/5868)
remains open.
