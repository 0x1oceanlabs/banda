/**
 * Which widgets the bar draws in each of its parts, as the look's `[bar]`
 * lists them (ADR 0024, decision 4), and the ids it has no widget for.
 * Pure, so plain tests cover it.
 */
import type { Bar, Problem, Setting } from "@banda/contract/look"
import { WORKSPACES } from "../../tiling/widget-ids"
import { CONNECTION, PROBLEMS, UPDATE } from "../widget-ids"

export const PARTS = ["left", "center", "right"] as const

export type Part = (typeof PARTS)[number]

/**
 * The window's widgets that always stand on the bar, and where one no part
 * lists goes: the Pager first on the left (ADR 0064, decision 2); the
 * update, the look's problems and the engine's connection last on the
 * right, so a Person's own `right` never hides them. Each shows only while
 * it has something to say.
 */
const ALWAYS: readonly { id: string; part: Part; first?: true }[] = [
  { id: WORKSPACES, part: "left", first: true },
  { id: UPDATE, part: "right" },
  { id: PROBLEMS, part: "right" },
  { id: CONNECTION, part: "right" },
]

/** Banda's own that stand last on the right where no part lists them:
 * in the new window the Person may take them off, and `[bar]`'s `off`
 * says so (#3920). */
export const OWN_RIGHT: readonly string[] = ALWAYS.filter(
  (one) => one.part === "right"
).map((one) => one.id)

/** Whether `id` always stands on the bar, wherever the Person moves it:
 * it tells of Banda, not of the work (ADR 0064, decision 3). */
const staysOn = (id: string): boolean => ALWAYS.some((one) => one.id === id)

/** What the window knows of an id: a widget it draws, one whose module the
 * engine does not run now, or none. */
export type Known = "shown" | "off" | undefined

/** What the bar takes an id for: one of `ALWAYS` is drawn unless the
 * window says it is off, as the new window says of the Tiling's. */
function alwaysOr(id: string, known: (id: string) => Known): Known {
  const is = known(id)
  return is !== "off" && staysOn(id) ? "shown" : is
}

/**
 * Each part's ids the bar draws, in order and each once, and a Problem at
 * the file's line for each id no module has, as `keys.toml`'s are. An id
 * whose module does not run is left out, and is no Problem. The window's
 * own that always stand on it (`ALWAYS`) go where it says when no part
 * lists them, unless they are off. In the new window (`next`) the
 * Person may take them off too: one `[bar]`'s `off` names stands in the
 * tray, and only that one (Roma, 2026-12-17, #3920; ADR 0064, decision
 * 3); and any other `off` names, though a part lists it, as Banda's
 * names the clock, which its lists keep for the old window (#2742, row
 * 57). One of Banda's own a part lists stands there all the same.
 */
export function placed(
  bar: Bar,
  known: (id: string) => Known,
  /** Each key of `look.toml`, and where it comes from. */
  keyed: Readonly<Record<string, Setting>> = {},
  next = false
): { parts: Record<Part, string[]>; problems: Problem[] } {
  const problems: Problem[] = []
  const taken = new Set(next ? (bar.off ?? []) : [])
  const drawn = new Set<string>()
  const parts = {} as Record<Part, string[]>
  for (const part of PARTS) {
    parts[part] = []
    for (const id of bar[part]) {
      const is = alwaysOr(id, known)
      if (is === undefined) {
        const key = `bar.${part}`
        const from = keyed[key]?.from
        problems.push({
          path: from?.path ?? "look.toml",
          ...(from?.line !== undefined && { line: from.line }),
          key,
          message: `${key} names "${id}", and no module has that widget`,
        })
      } else if (
        is === "shown" &&
        !drawn.has(id) &&
        (staysOn(id) || !taken.has(id))
      ) {
        drawn.add(id)
        parts[part].push(id)
      }
    }
  }
  for (const { id, part, first } of ALWAYS)
    if (!drawn.has(id) && known(id) !== "off" && !taken.has(id)) {
      if (first) parts[part].unshift(id)
      else parts[part].push(id)
    }
  return { parts, problems }
}
