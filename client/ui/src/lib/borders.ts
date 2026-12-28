/**
 * A border the Person drags to size what is beside it, as the hand feels
 * it: the same for every border, whoever draws it.
 */

/** How far, in pixels, the pointer goes before a press drags anything:
 * a click alone moves and sizes nothing. */
export const THRESHOLD = 4

/** A rem, in pixels: the root's size, as `[font] size` sets it. */
export function remInPx(): number {
  return parseFloat(getComputedStyle(document.documentElement).fontSize)
}
