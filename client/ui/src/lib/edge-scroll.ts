/** What scrolls while the pointer carries something near its edge: a
 * Strip, a list, a row of tabs. Whoever carries asks each move
 * (`onMove` of `frames.ts`). */

/** How wide an edge is to the pointer, at most, in pixels. */
const EDGE = 96

/** How wide the edge of what is `size` wide is: a quarter of it, so its
 * middle is none's, never more than `EDGE`. */
export const edgeOf = (size: number) => Math.min(size / 4, EDGE)

/** How fast it scrolls against its end, in pixels a frame. */
const FASTEST = 24

/** How fast it scrolls with the pointer `by` pixels into its edge, of
 * `edge`: from nothing at the edge's start to `FASTEST` against it. */
export function edgeSpeed(by: number, edge = EDGE): number {
  const into = Math.min(1, Math.max(0, by / edge))
  return into * into * FASTEST
}

/** Scrolls `element` by `by`: whether it moved. */
export function nudge(
  element: HTMLElement,
  side: "scrollTop" | "scrollLeft",
  by: number
): boolean {
  if (!by) return false
  const was = element[side]
  element[side] += by
  return element[side] !== was
}

/** How far, in pixels, what shows `size` from `from` scrolls this frame
 * with the pointer at `at`: back near its start, on near its end, each
 * `edge` wide. */
export function pushed(
  at: number,
  from: number,
  size: number,
  edge = EDGE
): number {
  return (
    edgeSpeed(at - (from + size - edge), edge) -
    edgeSpeed(from + edge - at, edge)
  )
}
