/**
 * Whether a Pane's own buttons fold into one ⋯ in its header (#4524,
 * variant A): they fold where the header, its title at its narrowest,
 * runs past its width with them, and come back as icons once its width
 * holds what it held without them and them again.
 */

/** A header's widths, in CSS pixels. */
export type Widths = {
  /** What it has: its `clientWidth`. */
  width: number
  /** What it holds, past its width too: its `scrollWidth`. */
  holds: number
  /** The Pane's own buttons, side by side. */
  own: number
}

/** The fold, and, while folded, what the header held without the
 * Pane's buttons as it folded. */
export type Fold = { folded: false } | { folded: true; rest: number }

export const UNFOLDED: Fold = { folded: false }

/** Less than this past its width is a rounding of the layout's. */
const SLACK = 0.5

/** The fold of a header measured `widths` wide, after `was`. */
export function foldOf(was: Fold, { width, holds, own }: Widths): Fold {
  if (!was.folded)
    return own > 0 && holds - width > SLACK
      ? { folded: true, rest: holds - own }
      : was
  return own > 0 && was.rest + own - width > SLACK ? was : UNFOLDED
}
