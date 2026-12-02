---
status: proposed
date: 2026-12-02
---

# A link to another machine's own address opens in Banda's browser, as a tab of that machine

_It amends [ADR 0120](0120-what-stage-2-left-for-another-machine-goes-by-the-roads-it-built.md),
decision 2 (a `Link` of arc's "opens in this device's browser through a
forward"), by the road of [ADR 0132](0132-an-agent-s-pages-run-in-a-chromium-of-its-own-machine-and-a-client-watches-them.md). It serves [the window's rules](../window.md): each thing in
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

The reason is two laws. The browser's acts are this device's, and a
device's act asked from another machine's Pane is refused (ADR 0106,
decision 3). And a tab of this device's, which holds the Person's
sign-ins, opens in no other machine's Project, where that machine's
Agents could drive it (ADR 0132, decision 1). Both stay.

ADR 0132 gave the page of arc's another place: a tab of arc's own, in
arc's Chromium, which a browser Pane draws from frames and the Person
acts in ("New tab on arc", its slice 3). It reaches arc's `localhost`
with no forward.

The more of the Person's Agents work on another machine, the more of
their links leave Banda this way.

## Decisions

_Decisions 1 to 5 were rewritten on 2026-12-02, the day this was merged,
before anything was built. As first written, another machine's address
went through a forward into a tab of this device's, in a Pane of that
machine's Project. ADR 0132's decision 1 refuses that: a tab of this
device's holds the Person's sign-ins, a browser Pane with one opens in no
other machine's Project, and there is no third kind of tab. ADR 0132's
slice 3, merged the same day, is the road: a machine's tab the Person
acts in._

1. **A click on another machine's own address, in a Pane of that
   machine's, opens it in Banda's browser as a tab of that machine**
   (ADR 0132): `localhost:3000` in arc's terminal, Task or file opens
   as "New tab on arc" does, at that address. The page loads on arc, in
   its Project's profile, and the Person watches and acts in it. No port
   is forwarded, and a phone and a web page open it the same way.

2. **A public page from another machine's Pane opens in this device's
   outer browser, as now.** As a machine's tab it would load with none
   of the Person's sign-ins and as a picture; as a tab of this device's
   it could not be in that machine's Project.

3. **A click with Ctrl or ⌘ opens outside Banda, always:** another
   machine's own address through ADR 0120's forward, as a click does
   today.

4. **Where that machine has no browser for Agents set up, a click is as
   it is today:** the forward, and this device's outer browser. Nothing
   is set up because a link was clicked.

5. **Under the pointer and in the menu a link says where it opens:**
   "Click to open in Banda, on arc · Ctrl+click to open in external
   browser" for the first, and today's words for the rest.

## Not decided here

- A public page in Banda's browser from another machine's Pane. It
  waits for a place a device's tab may open beside another machine's
  Panes.

## Plan

One slice, in the browser App and the three Panes that draw links (a
Task's, the terminal's, Files'): the click, the hint and the menu, and
the window's tests over arc that read where a link opens. The code is
ADR 0132's, which story 1 builds now: after its slice 4, or by it.

## Consequences

- A click on a dev server's address stays in Banda wherever the Agent
  works, on a phone too.
- A page of arc's opened this way is drawn from frames: enough to look
  at and try a server, and the outer browser is one key away for long
  work in it.
- A public link still opens in two places, by whose Pane it is in.
