/**
 * What an Arc's chat says of it in the new window (#3889; #2742, row 67):
 * since when it is away. Pure, so plain tests cover it.
 */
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
