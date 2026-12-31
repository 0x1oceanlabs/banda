---
status: accepted
date: 2026-12-31
---

# Banda Web installs and updates without an app store

_Accepted by Roma on 2026-12-31. It serves
[what we build](../what-we-build.md), principles 4, 6 and 9 and stories
1 and 5. It extends ADR 0089 (4, 8) and settles what a browser opens in
ADR 0177. Decision 4 changes how Electron starts and reaches machines._

If both mobile stores stop carrying Banda tomorrow, a Person must still
be able to install it, get a fix and work with their Agents from a phone.
We keep the native apps. No release of either app can be a prerequisite
for a release of Banda Web.

Today a machine serves the browser its page. The browser draws the Panes
itself, but skips a machine reachable only by relay. The native phone
already carries its page and dials with the Rust link. The
[browser trial](../research/2026-12-09-a-machine-dialled-by-its-key.md)
got a GET through a relay in Chromium. It did not pair a browser or run
a Banda session.

## Decision

1. **A computer can play either role or both** (ADR 0124, decision 10).
   A machine runs the engine and owns the work. A device runs a client
   and can reach several machines. Closing the client leaves the work
   running. A server needs no display. A device needs no local engine.

   | What we ship | Machine | Device |
   | --- | --- | --- |
   | Desktop on macOS, Windows and Linux | The same Rust engine as on a server, optional at run time | Electron, the usual desktop client |
   | Server, on the Person's computer or in Banda Cloud | Engine and CLI | No window required |
   | Native phone on iOS and Android | None required | React Native frame with the page in a WebView (ADR 0202) |
   | Web on phones and computers | None required | The same build in a tab and installed as a progressive web app (PWA) |

2. **The three frames share the client.** The Window chooses the layout
   from the space and input available (ADR 0089, decision 7). Installing
   the web page changes no such choice. A wide web window can show the
   Tiling. On a phone the Person goes from the Inbox to a Task and its
   Panes, in Web as in the native app. The native frame keeps its own
   navigation, gestures and message box.

   | Owner | What it decides |
   | --- | --- |
   | Engine and its Apps | Work, records, rights and whom to notify |
   | `sdk/contract` | The session protocol, retries, lost answers and resuming subscriptions |
   | `client/core` | Joining machines in one view, routing to the right one and what the device remembers |
   | `client/web` and the Apps' Panes | Drawing the work on the device from data and events |
   | Each frame through `Device` | What the device can do, from picking a file to showing a notification |

   The contract client and the core stay in TypeScript. An App asks for
   a capability through the same port on every device.

3. **One Rust link carries the client's sessions** (`platform/link`).
   The browser runs the link as WebAssembly. It shares the transport
   and dial by host key with native clients. Keep signing and storage
   behind the client's ports. The link never interprets an App's calls.
   A browser can still use a reachable HTTPS door. Its iroh route always
   uses a relay. Native iroh can go direct (ADR 0177, decision 4).

   Pairing and access stay at each machine's door. An invitation admits
   the first dial as in ADR 0214. It grants no lasting right at the
   relay. ADR 0124 (5) keeps the browser's device key non-extractable.
   How the WASM dial proves that same key to the relay after pairing
   remains to be demonstrated before shipping. Exporting the key to
   make a native binding work would change that decision.

4. **Electron can start and reach other machines with its own engine
   stopped.** This amends ADR 0086 (1) for a window used only as a
   client. In that case the native link takes the local engine's place
   as the single owner of route selection and reachability for the
   device (ADR 0164, decision 8 and ADR 0177, decisions 4 and 8, amended
   here). It tries the tailnet door before the relay. Main keeps the
   device key and the page shows the result. Neither makes a second
   judgement. When the local engine handles the routes, the link makes
   no competing attempt. The CLI and SSH provisioning are unchanged.

   A device remembers the host keys and routes it learned, enough to
   reconnect to each machine independently. These are a cache of the
   network's records (ADR 0164). This extends ADR 0152 (2, 6) to a
   desktop with no running engine. A remembered address grants no access.
   No machine has to stay up because it paired the device first.

   ADR 0146 (3, 4) takes the look from the local machine or the one
   serving the page. Which look to follow when there is neither stays
   open. Waiting for a theme must never block start or access to work.

5. **The whole web client ships as static files.** Publish Stable at
   `app.banda.so` and Dev at `dev.banda.so`. Ship the same files for a
   Person to serve on an HTTPS origin of their own. Keep the existing
   machine-served page. An invitation can be opened in an independently
   loaded client without fetching code from the invited machine.

   The Person trusts whoever can change the code at the chosen origin,
   including the code that reads an invitation. Keep that origin apart
   from the public site and untrusted HTML. Pair each origin separately.
   Serving the files, carrying bytes through a relay and providing a
   Banda account are separate jobs. With its own copy and a reachable
   tailnet door, Web needs none of Banda Cloud (ADR 0180).

6. **A release of Web stands on its own.** A service worker keeps a
   complete build together, including its WASM. With that copy still
   present, the client can start while the site is down. It shows cached
   views with their age and keeps drafts. Only a machine can confirm an
   action. On return from sleep the client reconnects to each machine
   and resumes its subscriptions. No background connection is assumed.

   Switch builds without losing pending work. Negotiate with each engine
   separately under ADR 0183, including support for the previous Stable.
   If a version prevents work, say which side needs an update and keep
   the other machines usable. Updating Web never updates an engine.

## How to tell

Install Web from a static copy on a phone without either store. Pair by
invitation, reach two machines and send a message. Close Web, stop the
first machine and take the static site offline. Reopen Web and answer a
Question on the second machine. Bring the site back with a new build and
take the update with a draft open. The draft must survive.

In Electron, leave the local engine stopped, connect to both machines
and keep working on one when the other goes away.
