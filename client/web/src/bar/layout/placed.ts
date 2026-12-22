/**
 * Which widgets the bar draws in each of its parts, as the look's `[bar]`
 * lists them (ADR 0024, decision 4), and the ids it has no widget for.
 * Pure, so plain tests cover it.
 */
import type { Bar, Problem, Setting } from "@banda/contract/look"
import { WORKSPACES } from "../../tiling/widget-ids"
import { CONNECTION, FLOW, PROBLEMS, UPDATE } from "../widget-ids"

export const PARTS = ["left", "center", "right"] as const

export type Part = (typeof PARTS)[number]

/** The update, Problems and connection stand last on the right where
 * no part lists them, unless the Person took them off (#3920). */
export const OWN_RIGHT: readonly string[] = [UPDATE, PROBLEMS, CONNECTION]

/** A saved bar can still name these widgets. Leave the lists intact. */
const HIDDEN: ReadonlySet<string> = new Set([WORKSPACES, FLOW])

/** What the window knows of an id: a widget it draws, one whose module the
 * engine does not run now, or none. */
export type Known = "shown" | "off" | undefined

/**
 * Each part's ids the bar draws, in order and each once, and a Problem at
 * the file's line for each id no module has, as `keys.toml`'s are. An id
 * whose module does not run is left out without a Problem. The Window's
 * own widgets (`OWN_RIGHT`) stay in any part that lists them, even the
 * default right. Otherwise they go on the right unless `off` names them.
 * Other widgets in `off` stay in the tray even if listed, as with the clock
 * (#3920, #2742 row 57).
 */
export function placed(
  bar: Bar,
  known: (id: string) => Known,
  /** Each key of `look.toml`, and where it comes from. */
  keyed: Readonly<Record<string, Setting>> = {}
): { parts: Record<Part, string[]>; problems: Problem[] } {
  const problems: Problem[] = []
  const taken = new Set(bar.off ?? [])
  const drawn = new Set<string>()
  const parts = {} as Record<Part, string[]>
  for (const part of PARTS) {
    parts[part] = []
    for (const id of bar[part]) {
      if (HIDDEN.has(id)) continue
      const is = known(id) ?? (OWN_RIGHT.includes(id) ? "shown" : undefined)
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
        (OWN_RIGHT.includes(id) || !taken.has(id))
      ) {
        drawn.add(id)
        parts[part].push(id)
      }
    }
  }
  for (const id of OWN_RIGHT)
    if (!drawn.has(id) && known(id) !== "off" && !taken.has(id))
      parts.right.push(id)
  return { parts, problems }
}
