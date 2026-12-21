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
change, a side panel split in two tiles, needs a new level in the Tiling's
model. A side panel of tabs needs none: the engine places an Agent's Panes
in a Deck right of its column already (ADR 0134).

Changing today's window in place would amend those ADRs one by one, while
the Person works in a window half old and half new. Roma chose otherwise
on 2026-12-13: "сделать как делают другие, строим новый интерфейс с
переключателем, потом старое удаляем". And for Workspaces, which the new
window puts aside: "оставить, пока мы его не переосмыслим".

## Outcome · 2026-12-21

The card became the default on December 17 (#4082). After several days
using it Roma confirmed the move and asked to finish the retirement
(#2742). #5010 completes decisions 1–4, 6 and 7. Decision 5 still holds.
Two Tasks can stand side by side in separate windows or browser tabs.
A panel can split into two tiles. Spaces remain a separate decision.

The desktop architecture test keeps the switch out. The window test in
`next-default.spec.ts` opens a saved Task with its tabs after a restart
with the old device preference. `next-tiles.spec.ts` checks arrangements
with columns on either side of the Thread.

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

   _Roma said it on 2026-12-17 ([#4057](https://github.com/0x1oceanlabs/banda/issues/4057)):
   a device that never chose draws the new window; one that chose keeps
   its choice, the old window too, and the switch stays. One that switched
   back before kept nothing then, so it comes to the new window once._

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
   2026-12-16, Roma: that aim is lifted. The whole chosen mock is carried
   into the new window first, then the old one goes; there is no date
   until the plan has one again, and `docs/now.md` says where it stands.

7. **The old window is frozen.** From slice 1, it gets fixes of bugs
   only. What is new for the window is built in the new one, by every
   track; a PR that adds to the old window is turned back to the new one.
   `docs/now.md` says so, so every session reads it (Roma, 2026-12-13).

## What is not decided here

- **When the first slice starts.** `docs/now.md` has the redesign's track
  at "no code"; starting it is Roma's word, and changes that page.
- **How the Person sees two Agents side by side.** One card shows one
  Task. While the old window stays behind the switch nothing is lost; it
  is answered, with its mock, before the old window goes.
- **What becomes of Workspaces** (decision 5).
- **How a side panel of two tiles sits in the Tiling's model**: with its
  slice, after 1.0.

## Slices

Roma chose on 2026-12-13 a narrow first slice, and what waits until after
1.0. Each step is a PR, its note in a sub-issue of #2742 first.

1. **The first slice, narrow.** The window a Person can work a day in:
   - the switch, its action, and the second shell;
   - the sidebar with its sections, drawn from the cards;
   - one card: the Agent's column, and its Panes as tabs at the right,
     on the Tiling as it is;
   - the Arcs' folder, a line each with its count (ADR 0187).
2. **The rest of #2742's rows**, a slice at a time, by what the Person
   misses of the old window first.
3. **The old window's removal** (decision 6).
4. **After 1.0**, each when it is asked for: dictation, the Agent's voice
   and its light; the bar's editor, its tray and a widget's own settings;
   the side panel split in two tiles. Their choices in #2742 stand; none
   holds the old window's removal, for the old window has none of them.

## Checks that hold it

- An architecture test that the old window's shell does not import the
  new one's, nor the new one the old one's.
- A test that the switch is the device's: turning it on one client leaves
  another client of the same engine as it was.
