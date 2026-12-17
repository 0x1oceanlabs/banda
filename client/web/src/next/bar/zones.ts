/**
 * Where a widget carried in Edit bar would stand (#2742, rows 32 to 34):
 * in one of the Bar's three parts, or off it, in the tray. Pure, so plain
 * tests cover it; what is written is `[bar]`'s lists (`bar/layout/`),
 * which say nothing of the tray: off the Bar is in none of them.
 */
import { type Layout, moved } from "../../bar/layout/arrange"
import type { Part } from "../../bar/layout/placed"

/** A part of the Bar, or the tray of those off it. */
export type Zone = Part | "off"

/** A place in a zone: among its other widgets, from 0. */
export type Spot = { zone: Zone; at: number }

/** A zone as it is drawn now, in the window's pixels. */
export type ZoneBox = {
  zone: Zone
  left: number
  top: number
  right: number
  bottom: number
  /** The middle of each of its widgets but the carried one, in order. */
  middles: readonly number[]
}

/** How far over or under a zone the pointer still goes to it, in pixels,
 * as in the old window: further away, a widget goes back. */
const AWAY = 48

/**
 * The place nearest the pointer at `x`, `y`. The tray is right under the
 * Bar, so it takes a widget only once the pointer is as low as it: on its
 * way along the Bar one passes it by. Those in the tray have no order of
 * their own: one goes last. None away from them all.
 */
export function spotAt(
  zones: readonly ZoneBox[],
  x: number,
  y: number
): Spot | undefined {
  let nearest: ZoneBox | undefined
  let least = Infinity
  let off = 0
  for (const one of zones) {
    if (one.zone === "off" && y < one.top) continue
    const across = Math.max(one.left - x, 0, x - one.right)
    const down = Math.max(one.top - y, 0, y - one.bottom)
    const far = Math.hypot(across, down)
    if (far < least) [nearest, least, off] = [one, far, down]
  }
  if (!nearest || off > AWAY) return undefined
  const { zone, middles } = nearest
  const at =
    zone === "off"
      ? middles.length
      : middles.filter((middle) => middle < x).length
  return { zone, at }
}

/** `layout` once the widget `id`, on the Bar or off it, goes to `spot`. */
export function arranged(layout: Layout, id: string, spot: Spot): Layout {
  if (spot.zone !== "off") return moved(layout, id, spot.zone, spot.at)
  const without = (ids: readonly string[]) => ids.filter((one) => one !== id)
  return {
    left: without(layout.left),
    center: without(layout.center),
    right: without(layout.right),
  }
}
