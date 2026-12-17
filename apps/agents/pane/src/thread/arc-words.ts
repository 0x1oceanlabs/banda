/**
 * What an Arc's chat and details say of it in the new window (#3889;
 * #2742, row 67): since when it is away, and what it hears. Pure, so plain
 * tests cover it.
 */
import type { ProjectId } from "@banda/contract"
import type { ArcOf } from "@banda/contract/agents"
import { clock } from "@banda/core/react"

/** "devbox arc away since 14:02 · 3 waiting": since when it was last
 * heard, the day too where that is not today's, and how many messages
 * wait for it on this device. */
export function awayWords(
  name: string,
  since: number | undefined,
  waiting: number,
  now: number
): string {
  const away =
    since === undefined
      ? `${name} is away`
      : `${name} away since ${clock(since, now, { hours: 24 })}`
  return waiting > 0 ? `${away} · ${waiting} waiting` : away
}

/** The Projects Arc `thread` hears, by `arcs`, its Project's: `null` for
 * every one, `[]` while it is asleep, as its Project is not trusted, and
 * none while `arcs` does not tell of it. */
export function heardBy(
  arcs: readonly ArcOf[],
  thread: string
): readonly ProjectId[] | null | undefined {
  const arc = arcs.find(({ task }) => task === thread)
  return arc && (arc.asleep ? [] : (arc.hears ?? null))
}
