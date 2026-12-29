---
status: accepted
date: 2026-12-28
---

# A border goes as far as the hand, and no set size holds it

_Accepted by Roma on 2026-12-29, who saw it built (#5752)._

_It serves [what we build](../what-we-build.md), principle 8 (built for one
Person first), and [the window](../window.md), principle 6: behaviour is
data in files the engine reads, and a file says only what is read. It
amends [ADR 0025](0025-the-workspaces-live-in-the-engine-and-the-mouse-works-them-as-niris.md),
decision 5, where it says a dragged size holds near a preset. The rest of
ADR 0025 stands._

## Context

ADR 0025, decision 5, made a dragged size hold for a moment near a step of
the widths or the heights, within `[columns] snap` pixels of it, `look.toml`'s
key. The new window (ADR 0188) kept it for its three borders, the
sidebar's, the Agent's column's and the line between the side panel's two
tiles: each held within 14 px of a set width, and drew the set widths as
dots with a tag over the border while it was dragged (#2742, row 53).

Roma worked with it and on 2026-12-28, approving the whole mock of Banda UI
(#5714), said the stop points at the borders are not needed. A border that
holds decides for the hand; the hand then fights it for the width it
wanted, which was two pixels from a set one.

## Decision

1. **A dragged border goes as far as the hand and no further.** Between
   the leasts of what it divides, it stands where the pointer is. No set
   size holds it, and nothing is drawn over it but its own line.
2. **The set sizes are the keys' alone.** `tiling.toml`'s `[columns]`
   `presets` and `heights` stay: the keys that step a width or a height go
   through them, as before.
3. **`[columns] snap` is read no more.** It leaves `look.toml`, its schema
   and Settings. A file that still says it is told so by name, as the look
   tells every key it has retired, and the rest of the file holds. The
   engine goes on answering `snap: 0`, which meant never, for a window of
   a build before that reads it (ADR 0119, decision 6); no window from
   here on does.
4. **A size the Person gave is kept as a share, and with none given the
   card is half and half.** The share is the engine's to keep, as it was
   (`workspaces.size`, `workspaces.tile_height`); a double-click on a
   border gives the half back, and on the sidebar's its own width.

## What it costs

A Person who liked the hold has no way to turn it on: there is one way a
border moves. A `look.toml` with `snap` reads as before but for a line
among its problems, until the key is deleted.

## Checks that hold it

- `platform/look/engine/tests/resolve.rs`: a file that says `snap` is told
  it is no longer used, and its other keys read.
- `client/desktop/e2e/next-widths.spec.ts`: each of the three borders is
  where the hand is at every move, ten pixels from a set size too, with
  nothing drawn over it; the half by default and by a double-click; the
  share kept as the window grows and as the page is built anew.
