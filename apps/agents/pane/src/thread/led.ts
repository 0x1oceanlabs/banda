/**
 * The Tasks an Arc leads, as its Tasks tab words them (#3886; #2742, row
 * 69): those its Agent started, of every Project and machine the window
 * lists, in four groups. How each stands is its engine's word (`standOf`),
 * so a Task stands here as it does in the sidebar. Pure, so plain tests
 * cover it.
 */
import type { ProjectId } from "@banda/contract"
import { callWordOf } from "@banda/ui/lib/stand-words"
import type { Listed, Lists } from "@banda/ui/pane"
import { atOf, standOf, wokeAt } from "@banda/ui/status"

/** A Task an Arc leads, and the Project that has it. */
export type Led = { project: ProjectId; listed: Listed }

/** The groups, in their order. */
export const GROUPS = ["Waiting on you", "Working", "Done", "Open"] as const
export type Group = (typeof GROUPS)[number]

/** The Tasks whose Agent's Task is `thread`, of all `lists` tell; none
 * its Person archived. */
export const ledBy = (lists: Lists, thread: string): Led[] =>
  Object.entries(lists).flatMap(([project, listed]) =>
    (listed ?? [])
      // What another App lists on a Task has no parent of its own.
      .filter((one) => one.parent === thread && one.on === undefined)
      .filter((one) => !one.archived)
      .map((listed) => ({ project: project as ProjectId, listed }))
  )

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

/** The moment `listed`'s time counts from, as its card's does. */
export const sinceOf = (listed: Listed, now: number): number =>
  atOf({ listed, stand: standOf(listed, now), woke: wokeAt(listed, now) })

/** `led` in their groups at `now`, the latest first in each; a group with
 * none is not there. */
export function grouped(
  led: readonly Led[],
  now: number
): { group: Group; tasks: Led[] }[] {
  const at = ({ listed }: Led) => sinceOf(listed, now)
  return GROUPS.map((group) => ({
    group,
    tasks: led
      .filter(({ listed }) => groupOf(listed, now) === group)
      .sort((a, b) => at(b) - at(a)),
  })).filter(({ tasks }) => tasks.length > 0)
}
