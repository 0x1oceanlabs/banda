---
status: accepted
date: 2026-12-14
---

# What a reply shows is looked at in Quick Look and kept as a Pane

_It serves [what we build](../what-we-build.md), principle 2 (text is the
common language: what the Person does with a button, an Agent does with
the same call) and the window's first rule, one thing in one place
([`window.md`](../window.md)). It amends ADR 0037, decision 6 (a Visual
opens over the window or as a Pane), and adds to ADR 0073, decision 7
(Quick Look), which stands._

A reply shows images, tables, diagrams and Visuals, and the Person's own
messages carry images. Each opened larger its own way: a Visual in a
dialog of its own with its zoom, a diagram in Streamdown's overlay, an
image in a small dialog with no zoom and no pan, a table not at all.
Agents write tables of tens of rows and ten columns, which a Thread a few
hundred pixels wide cannot show. Meanwhile the window has Quick Look, a
floating tile any module asks for (ADR 0073, decision 7), and Files has
viewers that zoom at the pointer, pan, and keep a table's header.

Roma decided on 2026-12-14, in a Task of the `ux` track, after research
(ChatGPT, Claude.ai, Notion's peek, macOS Quick Look, Cursor, Zed, NN/g
on overlays) and two live mocks; the plan is #3467.

## Decisions

1. **Three places, one rule each** (_decided_).
   - **In the Thread, a preview that fits its column.** It never traps
     the Person: what does not fit scrolls inside it or says how much
     more there is.
   - **Quick Look, to look.** The window's one floating tile, as for a
     file: the Thread stays seen around it.
   - **A Pane, to keep.** It stays beside the Thread while the talk goes
     on.

   _Not chosen:_ a Pane each time, as Claude.ai's artifacts; a glance
   would change the tiling. An overlay of the chat's own; it is the
   second door this ADR closes.

2. **The block's buttons sit above it, always shown** (_decided_). No
   label such as "Table · 24 rows": the content says what it is. Quick
   Look (⤢) and Open as Pane (▯) side by side, Copy where there is text.
   A code block keeps its language label and its Wrap and Copy. Space on
   a block, or a click on an image, is Quick Look.

   _Amended with the main screen (#5716), accepted by Roma on
   2026-12-29: with a mouse a table's buttons stand in its top
   right corner, over its head, and show while the table is under the
   pointer or holds the focus. On a touch screen they stay above it,
   always shown. In a Question's card a picture's buttons stand over the
   picture the same way, and on a touch screen they are always shown._

   _Amended (#5915), accepted by Roma on 2027-01-01 ("Строить всё"): the
   buttons are muted, and only the one under the pointer takes the text's
   colour. A table's column name that stands under them fades while they
   show._

3. **Quick Look steps through the Thread** (_decided_). ← and → go to
   the Thread's previous and next image, table, diagram or Visual, as
   the arrows go to the next file in Files. Esc closes it, ↵ keeps it as
   a Pane, ⌥Space fills the desk, as ADR 0073 says.

4. **One viewer per kind, wherever it is drawn** (_decided_). An image
   is drawn by the viewer Files draws a picture with: fitted, the wheel
   or a pinch zooms at the pointer, a drag pans, a double click gives
   100 % or fits again, the zoom bar at its foot. A diagram zooms and
   pans the same way. A table in Quick Look or a Pane has every row,
   its header kept, sorts by a click on a column, and offers Copy and
   Save as CSV. A Visual keeps its frame and zoom (ADR 0037). The chat
   draws no viewer of its own: it asks for Quick Look through
   `WindowApi.peek` with a Pane, and that Pane draws with the viewer.

5. **A large table in the Thread** (_decided_). About ten rows show; the
   rest scroll inside the block, its header and first column kept. Under
   it, its size ("48 rows · 10 columns") and **Expand all rows**, which
   grows it in the Thread, and folds it back.

   _Amended (#5915), accepted by Roma on 2027-01-01 ("Строить всё"): a
   table does not scroll up and down inside the Thread. Its words wrap to
   the talk's width, a short value stays on one line, and only a table of
   many columns scrolls, sideways and whole, its first column too; its
   edge fades where more columns follow. Of a longer one ten rows show,
   and under it "Show all 48 rows", then "Show less"; its size is not
   said. A column of numbers stands at the right, unless the Markdown
   aligns it. Quick Look and the Pane show a cell's words whole._

6. **Agents write as they write** (_decided_). Banda tells no Agent to
   move a large table into a file: Banda shows what it is given.

7. **"Show more" has one look** (_decided_). A long message, a plan and
   a subagent's report fold the same way, by one hook.

## What this changes

- ADR 0037, decision 6: a Visual opens in Quick Look, not in a dialog of
  its own; Open as Pane stays.
- Streamdown's own fullscreen of diagrams and tables is off.

## Not built yet

The slices of #3467, each shown to Roma before it merges:
1. Images (a reply's, a message's, an attachment's) in Quick Look and as
   a Pane.
2. Tables: the preview, Expand all rows, Quick Look and a Pane.
3. Diagrams and Visuals in Quick Look.
4. One "show more".
