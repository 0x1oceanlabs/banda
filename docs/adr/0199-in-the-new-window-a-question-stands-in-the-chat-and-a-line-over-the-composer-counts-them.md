---
status: accepted
date: 2026-12-16
---

# In the new window a Question stands in the chat, and a line over the composer counts them

_It serves [what we build](../what-we-build.md), story 1 (a Person sees
what waits for them and answers it). For the new window of ADR 0188 it
replaces ADR 0058, decision 6, first point. The old window stays as it
is._

By ADR 0058 a Question docks on the composer, and the chat keeps a line in
its place. One docks at a time. A Task may ask several things at once: its
Agent, each of its sub-agents, and what Banda's `ask` keeps past its turn
(ADR 0191). The others were counted nowhere, and an answer stood far from
what it was about.

Roma chose on 2026-12-12 between three ways, drawn in the prototype of the
new window: the first (row 55 of the decisions of
[#2742](https://github.com/0x1oceanlabs/banda/issues/2742)).

## Decisions

1. **A Question that waits is a card in the chat, where it was asked**
   (_decided_): who asks and how long ago, what, and its answers with their
   keys. A sub-agent's stands there too, and says who asks. Answered, it is
   what it was before: a line, or its sub-agent's row.

2. **One line over the composer counts them while any waits**
   (_decided_): "N questions wait", and the first. It opens to a row for
   each, and a row scrolls the chat to its Question and lights it. The line
   answers none. With none open there is no line.

3. **Nothing docks on the composer for a Question** (_decided_), but what
   an App draws itself in the Slot `thread.docked` (ADR 0132), as before.

4. **A message still says no to the Agent's own Question** (_decided_), as
   today.

5. **The keys answer only what is in sight** (the build's default, passed
   by central 2026-12-16; Roma's to change). Docked, a Question was always in sight, so Enter and Esc
   answered it from anywhere in the Pane. In the chat it may be scrolled
   away, and Enter could allow what nobody read. So:
   - they answer the Question in sight, with its answers; of several, the
     one that holds the focus, or else the first. That one alone shows its
     keys.
   - With none in sight, Enter in an empty composer brings the first into
     sight and answers nothing, and Esc does what it does with none open.

6. **Two things differ from the prototype** (the build's default, passed by
   central 2026-12-16; Roma's to change). A sub-agent's Question has the
   sign its row has, a triangle in the colour of what waits, as Banda gives
   no sub-agent a colour of its own. And the chat stops 64 px above the
   Question it goes to, not 24, as its edge fades there.

## What follows

- The card is one part with two places, `asking/Questions.tsx`. The docked
  place goes with the old window.
- The engine, the contract, the phone's page and a sub-agent's own Pane do
  not change.
