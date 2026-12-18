---
status: accepted
date: 2026-12-18
---

# The phone is a native frame, and a Pane in it is the page

_Accepted by Roma on 2026-12-18; proposed by the `phone` track (#2993), on Roma's words in
its Task of 2026-12-15 and 2026-12-17. It serves
[what we build](../what-we-build.md), principle 4 (the engine is the
operating system, the client is the browser) and story 1 (one Banda on
every machine). It amends ADR 0089, decisions 4 and 8, settles the
phone's line of ADR 0177, decision 4, and makes ADR 0124, decision 5,
exact for a phone. What was measured is in
[the phone spikes](../research/2026-12-18-phone-spikes.md): one Android
phone, a fake agent, nothing on iOS._

## Context

ADR 0089 made the phone a form of the one page: `client/web` at a phone's
width, with a stack of screens of its own. ADR 0177 left open who dials
from a phone: its page, as a browser's does, or its shell.

A page alone is not enough for a phone. A page in a browser has no UDP,
so it reaches a machine only through the relay. It cannot be woken, it
has no place for the device's key that outlives the browser's storage,
and its screens, gestures and message box do not feel like the phone's
own. Yet the Thread, a Question's form, the terminal and the files are
built once, in the page, and a second set in native code would be the
same rules in two places.

The spikes tried the middle: a native app that shows the page. On the
phone tried, the real Thread of a long Task painted in 1.5 s under a
native bar and message box, scrolled with no frame over 50 ms, and an
answer lost as it was sent recovered with no second action.

## Decision

1. **The phone's app is a native frame, one code for iOS and Android.**
   It is written with Expo and React Native. The frame draws the phone's
   own screens: the list of Tasks, a Task's bar and message box, the
   switch between a Task's Panes, the settings, the first run. It owns
   the gestures, the system's back, the keyboard and the notifications.
   This changes ADR 0089, decision 8: the phone's stack of screens is the
   frame's, not the page's.

2. **A Pane in the frame is the page.** `client/web` has an entry that
   gives one Pane's content and no shell of the window: no Tiling, no
   tile's border, no sidebar, no header.
   - The frame says which Pane it shows. The page does not find it by a
     list of its own.
   - The frame may ask for a Thread with no composer. A Question's card
     stays in the Thread, since its form is the page's.
   - The shell is left out by the entry, never hidden by styles.
   - The page lies in the app and is drawn on the phone. Only data
     crosses to the machine.
   This adds to ADR 0089, decision 4: the page has a third boot,
   `boot/phone.ts`, beside the desktop's and the browser's.

3. **The client's behaviour is in one place.** The frame and the page run
   the same `Engine` of `sdk/contract` and the same `client/core`. What
   they took from a browser they take by ports: a socket, signing and
   verifying, HMAC, random bytes, storage and the origin. No second
   client is written in another language. A rule of the protocol (a
   retry, a lost answer, a subscription's return) is written once, in
   TypeScript, and both sessions follow it.

4. **The link is the frame's, in Rust, and knows no word of the
   protocol.** A small crate in the app holds the device's secret, dials
   a machine by its host key with iroh (ADR 0177), carries the door's
   sessions as pipes of text, signs and verifies. This settles ADR 0177,
   decision 4, for the phone: the frame's link dials. The page does not
   dial in WebAssembly; it asks the frame for its socket and its
   signatures across the WebView's bridge.
   - One connection to a machine carries every session of the Device.
   - A machine's address is opaque to the frame and the page. The link
     has two kinds from the start: a machine's key, and a local one, for
     an engine on the phone itself. The second is tried in a test and
     built for no Person yet.

5. **The frame and the page are two sessions of one Device, at one
   origin.** The link names the origin, and both sessions say it. A
   machine refuses the same key at another origin, and a client takes
   that signed refusal for the machine's word, so two origins would read
   as a phone unpaired.
   - The device's key is an Ed25519 seed. A phone's secure hardware holds
     no Ed25519 key, so the seed is kept as an item of the Keychain on
     iOS, and wrapped by a key of the Keystore on Android. This makes ADR
     0124, decision 5, exact for a phone.

6. **Only the page's main document speaks to the frame.** A WebView's
   bridge reaches every document nested in the page.
   - The page is served to the WebView at an origin of the app's own, not
     from `file://`, whose origin is `null`.
   - The frame answers only a message that carries a token it wrote into
     the main document, and answers into the main document.
   - A Visual, a file's HTML and any document not Banda's never get the
     page's origin. A frame of the page's own origin could read the
     token.

7. **In the background the phone has no link.** The system drops an
   app's sockets within a minute, and cuts its network whole when the
   phone dozes. On return the frame and the page open their sessions
   again by themselves, and the Thread keeps its place.
   - An app the system stopped says no goodbye. The machine ends its
     connection by its own timer, as now.
   - What a Person is told while the app is away, a notification tells.
     Who is told is the machine's to decide (ADR 0196). The road of the
     notification is not decided here.

8. **The app's page is a client as any other is.** The app and a
   machine's engine are updated apart. They agree by ADR 0183: the
   `hello` says the range, and a refusal says which to update. The frame
   shows that refusal in its own words.

9. **The borders come with their checks, in the slices that build
   them.** The link's crate names no method and no message of the
   contract. The dial's settings (the ALPN, the endpoint's bounds) are
   written once: when they leave `platform/network` for a leaf both the
   engine and the link read, that slice changes the lists that hold iroh
   to the network module, on Roma's word. This ADR moves nothing by
   itself.

## What this ADR does not do

- **The notification's road:** which service sends it, and how its text
  stays closed to that service.
- **Bytes:** how the page gets a file, an image or a Visual's page with
  no HTTP address of the machine. A tool's image arrives inline today;
  nothing else was tried.
- **iOS.** The page was written and tried on Chromium. On an iPhone it
  runs on WebKit, and that is not measured.
- **An Agent on the phone itself.** Decision 4 keeps the gap; nothing
  more.
- **Which screens the first version holds.** That is the plan's, #2993.

## Consequences

- The `client` track gives the `Engine` and `client/core` their ports
  (step P4-13 of #2571) and `client/web` its entry for one Pane. Both
  serve the browser too: a Pane with no shell is what any place needs
  that shows one Pane.
- The phone's app adds a second language's build to a release: Rust for
  two systems, bound with UniFFI in an Expo module.
- The page in the app is some 11 MB, and the app with its page took
  about 450 MB of memory on the phone tried. A weaker phone will unload
  the page; the frame reloads it, as it does when the renderer dies.
- If WebKit breaks the page badly, the page is mended, which mends the
  browser on a Mac too. If it cannot be, decision 2 is what a new ADR
  changes.
