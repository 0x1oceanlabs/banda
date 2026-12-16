/**
 * How wide the sidebar is, which its right edge drags: in rem, so it
 * grows with `[font] size`. Banda draws it 16rem wide (`--sidebar-width`
 * in globals.css); a drag takes it from 13rem to 32rem, and never so wide
 * that no column fits beside it, which would hide it (ADR 0025,
 * decision 10).
 */
export const WIDTH = 16
export const MIN = 13
export const MAX = 32
/** Dragged this far, letting go hides the sidebar instead. */
export const HIDES = 9
/** How near 16rem a drag sticks to it. */
const STICKS = 0.375
/** The new window's set widths, which a drag there holds at: 220, 284 and
 * 340 px at the usual size (#2742, row 53). */
export const SET: readonly number[] = [13.75, 17.75, 21.25]

/**
 * The widest the sidebar goes in a window `window` rem wide, whose
 * columns are at least `column` rem: a rem is left for the gaps.
 */
export function widest(window: number, column: number): number {
  return Math.max(MIN, Math.min(MAX, window - column - 1))
}

/**
 * The width a drag to `rem` comes to: a quarter rem at a time, the
 * nearest of `set` when within `near` of it, from 13 to `max`.
 */
export function dragged(
  rem: number,
  max: number,
  set: readonly number[] = [WIDTH],
  near = STICKS
): number {
  const off = (width: number) => Math.abs(rem - width)
  const held = set
    .filter((width) => width <= max && off(width) < near)
    .sort((a, b) => off(a) - off(b))[0]
  const at = held ?? Math.round(rem * 4) / 4
  return Math.min(max, Math.max(MIN, at))
}

/** A width kept from before, as one Banda draws now. */
export function kept(rem: number): number {
  return Number.isFinite(rem) && rem > 0
    ? Math.min(MAX, Math.max(MIN, rem))
    : WIDTH
}
