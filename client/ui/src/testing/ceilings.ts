/**
 * A file's ceiling in lines, as the architecture tests hold it (#2797,
 * #3168): the TypeScript twin of `engine/src/apps.rs`'s `long_ceiling` and
 * `against_ceiling`. For tests alone: it reads the disk.
 */
/// <reference types="node" />
import { readFileSync } from "node:fs"

/** How many lines a ceiling stands above its file's, at least. */
const LONG_ROOM = 20

/** The ceiling of a file of `lines` (Roma 2026-12-12): its lines and at
 * least `LONG_ROOM` more, rounded up to 50, so two PRs that each add a few
 * lines to a file whose ceiling was just set cannot meet at it. */
export const longCeiling = (lines: number) =>
  Math.ceil((lines + LONG_ROOM) / 50) * 50

/** The lines of `file`, a path whole. */
export const linesOf = (file: string) =>
  readFileSync(file, "utf8").split("\n").length - 1

/** What is wrong with `name`'s `lines` against its `ceiling`: over it, with
 * the `road` out; or more than `slack` above `longCeiling` of its lines, or
 * no multiple of 50, whose ceiling then falls to the rule's. */
export function againstCeiling(
  name: string,
  lines: number,
  ceiling: number,
  slack: number,
  road: string
): string[] {
  if (lines > ceiling)
    return [`${name} has ${lines} lines, over its ceiling ${ceiling}: ${road}`]
  if (ceiling > longCeiling(lines) + slack || ceiling % 50 > 0)
    return [
      `${name} has ${lines} lines: its ceiling is ${longCeiling(lines)}, not ${ceiling} (#2797)`,
    ]
  return []
}
