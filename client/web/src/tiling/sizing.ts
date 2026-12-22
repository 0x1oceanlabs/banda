/** How far a card's border can go, and the stops along its way (#5054). */
import { free, share, type Width } from "./model"

/** How a dragged size comes to rest: the steps it holds at, how near, in
 * pixels, and how many pixels a whole share is. */
type Steps = {
  steps: readonly Width[]
  snap: number
  scale: number
}

/** The steps that stand between `least` and `most`, as a size can. */
export function fitting(
  steps: readonly Width[],
  least: number,
  most: number
): Width[] {
  return steps.filter((step) => {
    const at = share(step)
    return at !== undefined && at >= least && at <= most
  })
}

/** `at`, kept between `least` and `most`, and held at the nearest step
 * there within `snap` pixels of it, if one is. */
export function widthFor(
  at: number,
  { steps, snap, scale }: Steps,
  least = 0,
  most = 1
): Width {
  at = Math.min(most, Math.max(least, at))
  let best: { step: Width; off: number } | undefined
  for (const step of fitting(steps, least, most)) {
    const off = Math.abs((share(step) ?? at) - at) * scale
    if (off <= snap && (!best || off < best.off)) best = { step, off }
  }
  return best?.step ?? free(at)
}
