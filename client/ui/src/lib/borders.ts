/**
 * A border the Person drags to size what is beside it, as the hand feels
 * it: the same for every border, whoever draws it.
 */

/** How far, in pixels, the pointer goes before a press drags anything:
 * a click alone moves and sizes nothing. */
export const THRESHOLD = 4

/** How near a set width a border holds at it, in pixels
 * (#2742, row 53); not at all where the look's `snap` is 0. */
export const magnetOf = (snap: number) => (snap > 0 ? 14 : 0)

/** A rem, in pixels: the root's size, as `[font] size` sets it. */
export function remInPx(): number {
  return parseFloat(getComputedStyle(document.documentElement).fontSize)
}
