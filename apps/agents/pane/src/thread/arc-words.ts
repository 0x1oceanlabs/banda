/**
 * What an Arc's chat and details say of it in the new window (#3889;
 * #2742, row 67): since when it is away, and what it hears. Pure, so plain
 * tests cover it.
 */
import type { ProjectId } from "@banda/contract"
import type { Hears } from "@banda/contract/agents"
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

/** The Projects an Arc set to hear `hears` does hear: `null` for every
 * one, and `[]` while its own Project is not `trusted`, as it sleeps. None
 * where the window does not know that, or the list did not say. */
export function heardBy(
  hears: Hears | undefined,
  trusted: boolean | undefined
): readonly ProjectId[] | null | undefined {
  if (!hears || trusted === undefined) return undefined
  if (!trusted) return []
  return hears === "every" ? null : hears.projects
}
