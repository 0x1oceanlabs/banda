---
status: proposed
date: 2026-12-02
---

# A link from another machine's Pane opens in Banda's browser on this device

_It amends [ADR 0106](0106-another-machine-s-panes-run-on-its-engine-and-this-device-only-draws-them.md),
decision 3 ("a public page opens in this device's browser", call 5 A),
and [ADR 0120](0120-what-stage-2-left-for-another-machine-goes-by-the-roads-it-built.md),
decision 2 (a `Link` of arc's "opens in this device's browser through a
forward"). It serves [the window's rules](../window.md): each thing in
one place, and no second way for one click._

Roma, on 2026-12-02, of the two-machine test's finding (#1848), chose
that a click does one thing wherever the Agent works.

## Where it stands

A click on a web link opens it in Banda's browser, and a click with Ctrl
or ⌘ outside Banda. That holds only in a Pane of this machine's. In a
Pane of another machine's (a Task, a terminal or a file on arc) the same
click opens this device's outer browser, and the Person is out of Banda:

| The link | In this machine's Pane | In arc's Pane, today |
| --- | --- | --- |
| `https://example.com` | Banda's browser | the outer browser |
| `localhost:3000` | Banda's browser | the outer browser, through a forward of arc's port |

The reason is the router's law (ADR 0106, decision 3): the browser's acts
are this device's, and a device's act asked from another machine's Pane
is refused, "Not on arc yet". That law keeps one machine's values from
acting on another. A web address is no machine's value: a public page is
the same from anywhere, and arc's own address has its road here already,
the forward the Person's click asks (ADR 0120, decision 2).

The more of the Person's Agents work on another machine, the more of
their links leave Banda this way.

## Decisions

1. **A click on a web link opens it in Banda's browser on this device,
   in a Pane of any machine's.** A click with Ctrl or ⌘ opens it in this
   device's outer browser, as now. Under the pointer and in the menu a
   link says the same in both: "Click to open in Banda · Ctrl+click to
   open in external browser".

2. **Another machine's own address goes through ADR 0120's forward, into
   the Pane.** Its rules stay whole: only the Person's click forwards;
   the same port when it is free here, else the next, and the toast says
   so; loopback only; it ends with that machine's link. While that
   machine is away the click says so at once, and so where nothing
   listens on its port, and no Pane opens. The Pane's address is the
   forward's here, `localhost:<port>`.

3. **The road is the router's, with no flag on an action.** The
   browser's `browser.open` asked with an address, and no file, takes no
   Project's values: from another machine's Pane the router runs it on
   this device, where it refused it. Which machine the address is of is
   read from the Pane that asked, as `link.open` reads it now. An act of
   the browser's that takes that machine's values, as a file's path, is
   refused as before.

4. **A browser Pane at another machine's address that has no forward
   says so, and opens it on a click:** "localhost:3000 is arc's · Open
   from arc", as ADR 0120's decision 6 says of a Pane an Agent opened.
   So is one kept in the arrangement over a restart, or over that
   machine's going away.

5. **A device with no Banda browser, as a web page or a phone, is as it
   is:** a public page in its own browser, and "localhost:3000 is arc's ·
   Copy" where it opens no port.

## Not decided here

- An Agent's own pages on its machine (ADR 0132) are not touched: this
  is of the links a Person clicks.
- Whether the Pane's address bar shows arc's port or the one it has here
  when they differ.

## Plan

One slice, of the window alone: the router's rule with its test, the
three Panes' click, hint and menu (a Task's, the terminal's, Files'),
the browser Pane's "Open from arc" for a kept address, and the window's
tests over arc that read where a link opens. Then ADR 0106's and ADR
0120's lines and the words in `client/desktop/README.md`.

## Consequences

- A click on a link does one thing in every Pane.
- A page of arc's opened in Banda keeps this device's sign-ins and
  cookies for `localhost:<port>`, as one of this machine's own server
  does: two machines' servers at one port share them.
- The outer browser stays one key away, so nothing is lost.
