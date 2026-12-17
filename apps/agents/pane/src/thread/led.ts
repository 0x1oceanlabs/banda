/**
 * The Tasks an Arc leads, as its Tasks tab words them (#3886; #2742, row
 * 69): those its Agent started, of every Project and machine the window
 * lists, in four groups. How each stands is its engine's word (`standOf`),
 * so a Task stands here as it does in the sidebar. Pure, so plain tests
 * cover it.
 */
import type { Started } from "@banda/ui/hooks/use-item"
import { callWordOf } from "@banda/ui/lib/stand-words"
import type { Listed } from "@banda/ui/pane"
import { atOf, standOf, wokeAt } from "@banda/ui/status"

/** The groups, in their order. */
export const GROUPS = ["Waiting on you", "Working", "Done", "Open"] as const
export type Group = (typeof GROUPS)[number]

/** Those of `started` the tab shows: none its Person archived. */
export const ledOf = (started: readonly Started[]): Started[] =>
  started.filter(({ listed }) => !listed.archived)

/** The group `listed` is in at `now`. What waits on a fact goes on by
 * itself, so it is at work, as the sidebar's shelf has it. */
function groupOf(listed: Listed, now: number): Group {
  switch (standOf(listed, now)) {
    case "turn":
      return callWordOf(listed, now) === "Done" ? "Done" : "Waiting on you"
    case "working":
    case "waits_on":
      return "Working"
    default:
      return "Open"
  }
}

/** The moment `listed`'s time counts from, as its card's does; of one put
 * off, when it was, as the moment it comes back is yet to be. */
export function sinceOf(listed: Listed, now: number): number {
  const stand = standOf(listed, now)
  return stand === "later"
    ? (listed.later?.at ?? listed.changed)
    : atOf({ listed, stand, woke: wokeAt(listed, now) })
}

/** `tasks` in their groups at `now`, the latest first in each; a group with
 * none is not there. */
export function grouped(
  led: readonly Started[],
  now: number
): { group: Group; tasks: Started[] }[] {
  const at = ({ listed }: Started) => sinceOf(listed, now)
  return GROUPS.map((group) => ({
    group,
    tasks: led
      .filter(({ listed }) => groupOf(listed, now) === group)
      .sort((a, b) => at(b) - at(a)),
  })).filter(({ tasks }) => tasks.length > 0)
}
