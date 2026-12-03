/**
 * How a Visual's frame and its Thread talk (ADR 0037, decisions 4 and 5):
 * where the window serves its page, the look the page wears, and what the
 * page says back. The words are MCP Apps', as T3 Code's are, so the same
 * frame can host MCP Apps later. Main's part of the agents module serves
 * the page with the script that speaks them; the Thread's Pane speaks the
 * other side. Pure, so plain tests cover it.
 */

import type { Fit } from "@banda/contract/agents"
import { PASSED, SAID } from "@banda/contract/visual"

// What the page's own side and the check need of these words is the
// contract's (`@banda/contract/visual`), as the host's driver lays a
// page out too (ADR 0132, decision 7).
export {
  LOOK_KEY,
  lookedAt,
  lookMessage,
  PASSED,
  SAID,
  SANDBOX,
  type Theme,
  type VisualLook,
  visualLook,
  visualLookOf,
} from "@banda/contract/visual"

/** The host of `app://` that serves Visuals: an origin apart from
 * Banda's page. */
export const VISUALS = "visuals"

export const visualAddress = (project: string, visual: string): string =>
  `app://${VISUALS}/${project}/${visual}`

/** What comes first in the address of a Visual another machine keeps. */
export const ELSEWHERE = "of"

/** Where the window serves a Visual of another machine's (ADR 0106,
 * decision 6): `machine` is this device's name for it in `hosts.toml`,
 * and `token` the one its engine gave for the page (`agents.visual_link`),
 * an hour's. Never kept: a frame asks for it as it loads. */
export const visualAddressOn = (machine: string, token: string): string =>
  `app://${VISUALS}/${ELSEWHERE}/${machine}/${token}`

type PassedCode = (typeof PASSED)[number]

/** What each passed key types, as a US keyboard's does. */
const TYPES: Record<PassedCode, [string, string]> = {
  Escape: ["Escape", "Escape"],
  Equal: ["=", "+"],
  Minus: ["-", "_"],
  Digit0: ["0", ")"],
}

/** A key the page passed: its code and key, and what was held. */
export type Passed = {
  code: PassedCode
  key: string
  ctrlKey: boolean
  metaKey: boolean
  shiftKey: boolean
  altKey: boolean
}

/** How tall a frame grows to fit its page, in pixels. */
const FITS = { least: 80, most: 20_000 } as const

const within = (height: number) =>
  Math.min(FITS.most, Math.max(FITS.least, Math.ceil(height)))

/** How tall a frame `width` wide is before its page says: the height the
 * machine's browser found at the widest width laid out that fits in it
 * (the narrowest, in a narrower frame), or else the Agent's. `fits` come
 * narrowest first, as it lays them out. */
export function heightAt(
  fits: readonly Fit[],
  width: number,
  height: number
): number {
  const fit = fits.findLast((one) => one.width <= width) ?? fits[0]
  return within(fit?.height ?? height)
}

/** The zooms a Visual's preview steps through, as a browser's do,
 * from 50 to 200 % (ADR 0037, decision 6). */
export { ZOOMS } from "@banda/ui/lib/zoom"

export type Heard =
  | { kind: "size"; height: number }
  | { kind: "link"; url: string }
  | { kind: "key"; key: Passed }

const held = (said: Record<string, unknown>, name: keyof Passed) =>
  said[name] === true

/** What a page said, if it is something the window takes. */
export function heard(data: unknown): Heard | null {
  if (typeof data !== "object" || data === null) return null
  const { method, params } = data as { method?: unknown; params?: unknown }
  const said = (params ?? {}) as Record<string, unknown>
  if (method === SAID.size && typeof said.height === "number") {
    if (!Number.isFinite(said.height)) return null
    return { kind: "size", height: within(said.height) }
  }
  if (method === SAID.link && typeof said.url === "string") {
    const url = URL.parse(said.url)
    return url && (url.protocol === "https:" || url.protocol === "http:")
      ? { kind: "link", url: url.href }
      : null
  }
  if (method === SAID.key) {
    const code = PASSED.find((one) => one === said.code)
    const ctrl = held(said, "ctrlKey") || held(said, "metaKey")
    // Esc on its own; the rest with Ctrl or ⌘.
    if (!code || (code === "Escape") === ctrl) return null
    return {
      kind: "key",
      key: {
        code,
        key: TYPES[code][held(said, "shiftKey") ? 1 : 0],
        ctrlKey: held(said, "ctrlKey"),
        metaKey: held(said, "metaKey"),
        shiftKey: held(said, "shiftKey"),
        altKey: held(said, "altKey"),
      },
    }
  }
  return null
}
