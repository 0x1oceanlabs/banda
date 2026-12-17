# The phone spikes: what was measured, 2026-12-15 to 2026-12-18

Evidence for [ADR 0202](../adr/0202-the-phone-is-a-native-frame-and-a-pane-in-it-is-the-page.md),
from the `phone` track's spikes (#2993). It is evidence, not a decision.

## Source and limits

- **The code** is a spike outside this repository (an Expo app, two Rust
  crates) and an unmerged branch `spike/phone-ports` of it. None of it is
  the app.
- **The phone:** one Pixel 10a, Android 17, arm64, WebView 159. No other
  phone, and **nothing on iOS**: no line ran on WebKit.
- **The machine:** a trial engine on a server in another network, with
  the fake agent, which answers at once. A test relay of our own, not
  `relay.banda.so`.
- **The numbers** are of one or two runs each, never medians.
- Day 0 ran with no phone: Node, a Hermes built from source, and a release
  APK on an x86_64 emulator.

## The client outside a browser

- `sdk/contract`'s `Engine` and `askAtDoor` run under Hermes 1.0 (React
  Native 0.88) with no change of behaviour, given six ports: a socket,
  signing, verifying, HMAC, random bytes and the origin. The sketch
  changes 6 files, +103 −32 lines.
- A live run was recorded and replayed under Hermes: 0 frames differed.
- `client/core`: 68 exports load; `shownProjects` fails (`toSorted` is not
  in Hermes), #3595.

## The link

- A Rust crate with iroh 1.7 dials an engine's door by its host key
  through a relay, with the endpoint's settings of `relayed.rs` copied,
  and carries the door's WebSocket sessions as pipes of text. It knows no
  word of the protocol.
- One QUIC connection carries every session of the Device. The first
  socket opens through the relay (about 180 ms), the next ones on the
  direct path (about 45 ms).
- Rust, UniFFI (Kotlin) and a local Expo module build on Expo SDK 58 with
  no version held back. A clean build takes 6 to 9.5 minutes. The library
  with iroh is 4.86 MB for arm64.
- On Android iroh needs a JNI entry with the JavaVM and the Context:
  without it the first dial ends the process.
- The bridge to Rust costs, a call: 38 µs with no work, 51 µs to sign,
  109 µs to verify.

## One Task, on the phone

| What | Result |
| --- | --- |
| Pairing by an invitation, to an open session | 0.5 s |
| An answer lost as it was sent | recovered in 0.3 to 0.83 s, with no second action |
| A Question answered from another device | its card gone within 0.52 s |
| Two sessions of one Device at one origin | both open in 0.6 s; one closed, the other reads on |
| The same Device at another origin | refused, `forbidden`, signed by the machine |

## The real page under a native frame

The page is `client/web`, built for the phone, shown in the app's WebView
under a native bar and a native message box. Its session goes across the
WebView's bridge and the link. The Task held more than 700 entries.

| What | Result |
| --- | --- |
| Start to the Thread painted | 1.5 s |
| Scroll, 12 flings | p50 16.7 ms, p90 33.3 ms, worst 50 ms; 60 Hz on a 120 Hz screen |
| A message from the native box | in the Thread at once; the call answered in 64 ms |
| The keyboard | the box sits on it; a Thread at its end stays there |
| Text selection in a code block | works, with the page's desktop menu |
| Across the bridge in 3.5 minutes | 247 frames, 820 kB, the largest 156 kB |
| Memory | the app 248 MB, the WebView's renderer 205 MB |
| The page in the APK | 11.3 MB, 2989 files |

## Losses

| What | Result |
| --- | --- |
| 10 s in the background | nothing dropped |
| 60 s and 5 minutes | both sockets drop at second 38; back in 0.2 to 0.35 s on return, the scroll's place kept, no reload |
| The WebView's renderer dies | the frame reloads the page; the Thread is back in 2.35 s; the frame's session lives on |
| The process is killed | a cold start reaches the Thread in 1.63 s; the key and the pairing are kept |
| Doze, the screen off for minutes | the app loses the network whole, though the phone has it |

## What was found wrong

- The WebView's bridge reaches every nested document. A sandboxed frame
  and a `data:` frame were refused by a token the main document holds; a
  frame of the page's own origin can read its parent, so it can take the
  token.
- The page delivered over `file://` has the origin `null`.
- The page cannot be told to show a Task another session opened: the
  spike taps the list's row, and Panes pile up.
- The page raises its own keyboard unless its composer is hidden, and the
  window's shell shows around the Thread unless styles hide it.
- An app the system killed does not say goodbye: the engine keeps its
  connection 35 to 55 s.

## Not tried

iOS and WebKit; a change of network; `relay.banda.so`; files, PDFs and
Visuals in a Thread (a tool's image arrives inline and shows); a real
Agent streaming while the Thread scrolls; the swipe between screens; the
notification; an input method, accessibility; a second phone.
