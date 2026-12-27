/**
 * What waits for an Arc's Person, in one list (#5598): its own open
 * Questions, those of the Tasks it leads, and the steps of its Plan that
 * wait. The list's length is the one count of it: over "For you" on the
 * Arc's desk, on the desk's button at its head, on its line in the
 * sidebar and in the line over its message box. Nothing else counts an
 * Arc's Questions or its waiting steps. Pure, so plain tests cover it.
 */
import type { Started } from "../hooks/use-item"
import type { Listed, Need } from "../pane"
import { asleep } from "../status"

/** One thing that waits for the Person: a `Need`, and the Task that asks
 * where it is one the Arc leads, not the Arc itself. */
export type ForYou = Need & { task?: Started }

/**
 * All that waits at `now` for the Person of the Arc whose own needs are
 * `own` (`Listed.needs`), which leads `led`: the Questions first, the
 * oldest first, each once by its id, then the steps that wait. A step
 * that last changed at a Question in the list is that Question, said
 * once. A Task its Person put off calls no one until it wakes, so what it
 * asks is not here.
 */
export function forYou(
  own: Listed["needs"],
  led: readonly Started[],
  now: number
): ForYou[] {
  const asks = new Map<string, ForYou>()
  for (const one of own ?? []) if (!one.step) asks.set(one.id, one)
  for (const task of led.filter(({ listed }) => !asleep(listed, now)))
    for (const one of task.listed.needs ?? [])
      if (!one.step && !asks.has(one.id)) asks.set(one.id, { ...one, task })
  const steps = (own ?? []).filter(
    (one) => one.step && !(one.item && asks.has(one.item))
  )
  return [
    ...[...asks.values()].sort((a, b) => (a.at ?? 0) - (b.at ?? 0)),
    ...steps,
  ]
}
