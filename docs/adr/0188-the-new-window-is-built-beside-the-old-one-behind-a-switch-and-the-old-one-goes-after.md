---
status: accepted
date: 2026-12-13
---

# The new window is built beside the old one, behind a switch, and the old one goes after

_It serves [what we build](../what-we-build.md), principle 8 (built for one
Person first), and [the window](../window.md), its order: the structure
first. It decides how #2742, the window-space redesign, reaches the code.
It amends no decision of a standing ADR now: those of today's window bind
it until it goes (decision 3)._

Roma redesigned the window in #2742, from 2026-12-09 to 2026-12-13: one
sidebar as the navigation, one card for a Task (the Agent's column and a
side panel beside it), no sideways Strip, Arcs in a folder at the sidebar's
top (ADR 0187). Each choice is a row of the redesign's decisions, written
in #2742 with the prototype's file that shows it. A pass over the code
(`docs/research`, 2026-12-13, in #2742) found that the design goes against
some twenty decisions of standing ADRs (0005, 0024, 0025, 0064, 0065, 0066,
0098, 0102, 0110, 0127, 0134, 0135, 0143 and others), and that the largest
change, the side panel, needs a new level in the Tiling's model.

Changing today's window in place would amend those ADRs one by one, while
the Person works in a window half old and half new. Roma chose otherwise
on 2026-12-13: "сделать как делают другие, строим новый интерфейс с
переключателем, потом старое удаляем". And for Workspaces, which the new
window puts aside: "оставить, пока мы его не переосмыслим".

## Decision

1. **The new window is built beside the old one, in code of its own.** It
   is a second shell of the page, in a folder of its own in `client/web`.
   It shares what both need: the contract, the client's core, Banda UI and
   the Panes the modules give. The old window does not import the new one,
   nor the new one the old one's shell; what both use moves to the shared
   part, with one owner.

2. **A switch chooses which one this device draws.** Which window is drawn
   is a view, so the device's (the window's principle 5): one device may
   try the new window while another keeps the old one. The switch is a
   setting with an action of its own name, so the CLI and an Agent turn it
   as the window does (principle 3). The old window is drawn by default
   until Roma says the new one is.

3. **The ADRs of today's window bind the old window until it goes.** The
   new one follows this ADR, ADR 0187 and the ADRs its slices write. Where
   a new slice goes against a standing decision, it says so in its note
   and amends that decision for the new window only. Rules that bind every
   window bind it too: the window's six principles, Banda UI and its look
   checks (ADR 0113), the contract written once (ADR 0014), only
   transforms animate (ADR 0088, decision 2), and stepped loops (ADR 0117).

4. **The engine serves both.** What the new window needs of the engine is
   added beside what the old one reads, never changed under it: a new
   fact, method or field, and the old window goes on. The engine decides
   for both, as the window's principle 2 has it; the new window counts and
   places nothing itself.

5. **Workspaces stay in the engine as they are.** The new window does not
   show them, and nothing of them is removed or changed for it. They are
   thought anew later, with a decision of their own.

6. **The old window goes when the new one does what it does.** A list of
   what the old window does is kept with the plan; once each line works in
   the new one and Roma says so, the switch, the old shell and its tests
   are removed in one PR, and the ADRs that bound only the old window are
   marked done in the index, each with a note.
   The aim is a month after slice 1 merges (Roma, 2026-12-13): a date the
   plan keeps, so the two windows do not live side by side for long.

7. **The old window is frozen.** From slice 1, it gets fixes of bugs
   only. What is new for the window is built in the new one, by every
   track; a PR that adds to the old window is turned back to the new one.
   `docs/now.md` says so, so every session reads it (Roma, 2026-12-13).

## What is not decided here

- **How the side panel sits in the Tiling's model** (two tiles with tabs
  beside the Agent's column): the first slice's note, in the engine.
- **What becomes of Workspaces** (decision 5).
- **The look of an Arc**, the bar's widgets' own settings, voice: their
  own slices, each after its mock.

## Slices

1. **The switch and an empty new shell**: the setting, its action, the
   second shell drawing the sidebar's list from the cards. A note in a
   sub-issue of #2742 first.
2. **The card**: the Agent's column and the side panel, with the Tiling's
   new level in the engine.
3. **The sidebar**: sections, Pinned, the Arcs' folder (ADR 0187).
4. Then the rest of #2742's rows, a slice at a time, and the old window's
   removal (decision 6).

## Checks that hold it

- An architecture test that the old window's shell does not import the
  new one's, nor the new one the old one's.
- A test that the switch is the device's: turning it on one client leaves
  another client of the same engine as it was.
