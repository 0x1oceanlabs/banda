/**
 * An Arc's chat in the new window (#3881; #2742, row 68; ADR 0187): a
 * messenger with an assistant. Which lines are the Arc's own, and which of
 * them its orb stands beside: the first of each run, as a messenger shows
 * who speaks once. Pure, so plain tests cover it.
 */
import type { Item } from "@banda/contract/agents"
import type { Line } from "./timeline"

/** Whether the Person wrote `line`: it stands at the right. Every other
 * line leaves the orb's room at the left. */
export const isPersons = (line: Line): boolean =>
  line.kind === "item" &&
  line.item.body.kind === "message" &&
  line.item.author.kind === "person"

/** Whether `line` is the Arc's own, its messages and its work: not what
 * the Person wrote or asked for, nor another Task's message, as `byTask`
 * says, nor Banda's word, as that the chat moved to another account. */
const isArcs = (line: Line, byTask: (item: Item) => boolean): boolean =>
  line.kind !== "item" ||
  (line.item.author.kind !== "person" &&
    line.item.body.kind !== "moved" &&
    line.item.body.kind !== "notice" &&
    !byTask(line.item))

/** Whether the Arc's orb stands beside `line`, or beside what the Arc does
 * after the last, "next", where it comes after `before`: the Arc speaks
 * there, and did not just before. */
export const orbAt = (
  line: Line | "next",
  before: Line | undefined,
  byTask: (item: Item) => boolean
): boolean =>
  (line === "next" || isArcs(line, byTask)) &&
  (before === undefined || !isArcs(before, byTask))

/** Only the run still at the end of the chat shows the Arc's live face.
 * If it hasn't spoken yet, the queued line can take that place. */
export function liveOrbAt(
  lines: readonly Line[],
  byTask: (item: Item) => boolean
): number {
  let at = lines.length
  while (at > 0 && isArcs(lines[at - 1]!, byTask)) at--
  return at
}
