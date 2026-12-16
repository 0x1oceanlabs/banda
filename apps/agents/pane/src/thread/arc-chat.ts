/**
 * An Arc's chat in the new window (#3881; #2742, row 68; ADR 0187): a
 * messenger with an assistant. Which lines are the Arc's own, and which of
 * them its orb stands beside: the first of each run, as a messenger shows
 * who speaks once. Pure, so plain tests cover it.
 */
import type { Item } from "@banda/contract/agents"
import type { Line } from "./timeline"

/** Who a line is of: the Person, another Task whose Agent wrote here, as
 * `byTask` says, or the Arc, whose every other line is: its messages and
 * its work. */
function whose(line: Line, byTask: (item: Item) => boolean) {
  if (line.kind !== "item" || line.item.body.kind !== "message") return "arc"
  if (line.item.author.kind === "person") return "person"
  return byTask(line.item) ? "task" : "arc"
}

/** Whether the Person wrote `line`: it stands at the right. Every other
 * line leaves the orb's room at the left. */
export const isPersons = (line: Line): boolean =>
  whose(line, () => false) === "person"

/** Whether the Arc's orb stands beside `line`, which comes after `before`:
 * the Arc speaks there, and did not just before. */
export const orbAt = (
  line: Line,
  before: Line | undefined,
  byTask: (item: Item) => boolean
): boolean =>
  whose(line, byTask) === "arc" &&
  (before === undefined || whose(before, byTask) !== "arc")
