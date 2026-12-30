---
status: accepted
date: 2026-12-28
---

# Banda UI has two sizes of words and one set of measures

_Accepted by Roma on 2026-12-29, who saw it built (#5752)._

_Amended 2026-12-29 (#5762): the message box has two rows, the words and
under them the controls, so 44 is no longer its height._

_Amended 2026-12-30 (#5777): the set names a gap of 2 and the 80 ms of
what goes, as the look Roma accepted has both. 36 is no height of the
set. The check of decision 6 is there, and holds weights and times too._

_It serves [what we build](../what-we-build.md), principle 3 (everything
is an App: the Window and every App draw with one vocabulary), and is
step 1 of the plan #5714. It amends
[ADR 0113](0113-banda-ui-is-one-vocabulary-the-window-and-every-app-draw-with.md),
decisions 3 and 7, and
[ADR 0058](0058-the-thread-reads-as-a-quiet-document.md), decision 1
where it says a size, and decision 2 where it says the words grow with
the Pane._

On 2026-12-28 Roma approved the whole mock of Banda UI, the page of
elements and the Window drawn with them: «хорошо давай принимаем, идем по
шагам» (good, we take it, let us go step by step). The mock has fewer
sizes than the code: eight levels of type became two sizes of words, and
every height, gap and sign's size is one of a short set. This page says
that set. The plan #5714 carries it into the Window, step by step.

## What was there

- **Type:** eight levels (ADR 0113, decision 3): heading 18/26, title
  16/24, prose 14/22 and 15/24 in a wide Pane, UI 14/20, code 12.5/20,
  meta 12/16, small 11/14, figure 28/32.
- **Lengths:** Tailwind's steps with halves (ADR 0113, decision 7), so a
  row was 30 in a menu and 28 in the list, a button's sides 10, a sign
  12, 13, 14, 15 or 16.
- **Light's grey:** quiet words `#71717a`, 4.8 to 1 on white and under
  4.5 on every fill: 4.1 on the desk, 3.9 on the open row of the list.
- **Under the hand:** `muted` here, `accent` there, `input` at 50% on a
  dark outline: three fills for one thing.
- **The Mark** turned about a point of the logo, so in a Thread's place
  its middle stood a pixel left of the place's and most of one above.

## Decision

1. **Words have two sizes, 14 and 12, and the figure.**

   | Level | Size / line | For | Weight |
   |---|---|---|---|
   | `text-prose` | 14/22 | what one reads: a reply, the Person's message, at any width | 400; a heading in a reply 600 |
   | `text-ui` | 14/20 | rows, work lines, menus, controls, a head | 400; a head, and a row that calls, 500 |
   | `text-code` | 12/20 | code, diffs, commands, paths | 400 |
   | `text-meta` | 12/16 | what is quiet: times, counts, captions, a key, a tag, a label | 400 |
   | `text-figure` | 28/32 | the one number a Pane is about | 600 |

   - A heading is not larger than its text: in a reply it is prose at
     600, and the head of a dialog or a page is UI at 500.
   - `heading`, `title`, `prose-wide` and `small` are no levels. Their
     tokens are in `RENAMED`: a theme or a Visual that names one gets
     `prose`, `ui`, `prose` or `meta`, and is told the name it is now.
   - `text-title`, `text-heading` and `text-small` land on a level as
     Tailwind's own names do (ADR 0113, decision 8), so a branch written
     before still draws, and the look check refuses them by name.
   - A Thread's words are one size at any width. Its room still follows
     the Pane (ADR 0058, decision 2): the sides are 16, and 24 from 40rem.
   - Each level still grows with the theme's font size, as `macos`'s 13.
   - A field in the phone's form is 16 (`--touch-text`): Safari on an
     iPhone zooms into a field of less. That is the platform's need
     there and no third size.

2. **Light's quiet words and signs read at 4.5 to 1 on each ground.**
   In Banda's own theme, light: quiet words `#5f5f67`; destructive and
   removed `oklch(0.495 0.23 27.3)`; added `oklch(0.475 0.13 150)`; a
   Project's sign violet `oklch(0.45 0.15 300)`, magenta
   `oklch(0.47 0.15 340)`, yellow `oklch(0.47 0.1 95)`, teal
   `oklch(0.46 0.08 195)`, sand `oklch(0.47 0.07 65)`. Dark's read
   already and stay. The grounds are every surface (the tile, a card, a
   popover, the panel, the desk, a block, the raised fill), each as it
   is, and a tile, the panel and the desk under the hand and where one
   is. The colours that call (attention, working,
   woke) are marks, seen by their shape and colour, and are not measured
   as words.

3. **One set of measures.** An element of `@banda/ui` has them, and a
   screen does not set them again:

   | | |
   |---|---|
   | Signs | 16 beside words of 14, 14 beside words of 12, an arrow 12 |
   | Heights | 32 a row, a button, a field; 28 a small button; 24 a control of 12; 44 a head, a line over the message box; 48 a row of two lines; 20 a tag, 16 a count |
   | Gaps | 4, 8, 12, 16, 24; 1 between rows; 2 between small buttons side by side, and between a name and its line. A sign and its words: 8 at 14, 4 at 12 |
   | Inside | 12 to words, 8 to a sign |
   | Corners | 28, 20, 14, 11, 8, 4 and round (ADR 0080, decision 6, which stands) |
   | Motion | 120, 200, 320 ms, 80 for what goes, and only where it says something |

   The corner of 4 is a mark's, a box to tick or a key's cap: half the
   small corner and never above 4, worked out by `@banda/ui`
   (`rounded-mark`), so a theme says nothing new. A box of 16 with the
   small corner is round, and reads as "one answer only".

   Tailwind's half steps are no part of the set for a height, a gap or a
   sign's size. They stay where they are until the Window's screens are
   drawn on the set (the plan's steps 2 and 4).

4. **The Mark turns about its own middle,** in a Thread's place and an
   Arc's: its box's middle is the hat's, and a triangle steps back by
   what its shape lies off it. So it stands in the middle of its place
   at any size. In the logo the hat keeps its place over the tiles.
   Claude Code's character is drawn a unit to a pixel at an emblem's
   usual 14: 16 wide on whole pixels, in a sign's place of 16.

5. **Under the hand is one fill.** What can be pressed stands on the
   text at 5% under the pointer, and at 8% where one is: the open row, a
   pressed or open button, a menu's row under the hand or the keys, which
   move one mark there. A filled button goes to 90% of its fill. No
   light, no glow. A dark outline keeps its own fill of `input`, at rest
   and under the hand, until the kinds of a button are looked at whole.

6. **What holds it.**
   - The token list and the look check: the levels are the five above,
     and a class of a level that went is refused with the one to write.
   - A test over Banda's theme, light and dark: decision 2's colours on
     its grounds (`platform/look/engine/tests/themes.rs`).
   - A test on the Mark: each state's drawn middle is its box's, within
     half a pixel of a mark 16 across (`banda-mark.test.tsx`).
   - The look check refuses a height, a gap, a sign's size, a weight or
     a time off the set, with a list that only falls (`look-measures`,
     the plan's step 3). It does not see the room inside a thing, nor
     which sign stands beside which words.

## Changes

- ADR 0113, decision 3: the scale is decision 1's five levels. "A size
  does not change" stands.
- ADR 0113, decision 7: for a height, a gap and a sign's size the
  vocabulary is decision 3's set, not every step of Tailwind's with its
  halves. A literal length in brackets is still refused.
- ADR 0058, decision 1: its type line is decision 1's (code 12/20, a
  heading 14 at 600); its icons are 16 beside 14 and 14 beside 12. Its
  decision 2: the words do not grow from 40rem; the sides do.
- The design reference, "Type", "Icons", "Radii and spacing" and "Motion
  and rhythm", and the kit: with this page's PR.

## Not decided here

- How the list, the talk and the message box are drawn with the set:
  the plan's step 2. The rest of the Window: step 4.
- The looks of the button's kinds (which is quiet, how Delete stands)
  and its words' weight: with step 2, on the main screen.
