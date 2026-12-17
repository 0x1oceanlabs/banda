/** What scrolls while the pointer carries something near its edge: a
 * Strip, a list, a row of tabs. Whoever carries asks each move
 * (`onMove` of `frames.ts`). */

/** How wide an edge is to the pointer, at most, in pixels. */
export const EDGE = 96

/** How fast it scrolls with the pointer `by` pixels into its edge, of
 * `EDGE`: from nothing at the edge's start to `fastest` against it. */
export function edgeSpeed(by: number, fastest = 24): number {
  const into = Math.min(1, Math.max(0, by / EDGE))
  return into * into * fastest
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
 * with the pointer at `at`: back near its start, on near its end. */
export function pushed(at: number, from: number, size: number): number {
  return edgeSpeed(at - (from + size - EDGE)) - edgeSpeed(from + EDGE - at)
}
