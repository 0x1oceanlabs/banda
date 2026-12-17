/**
 * This machine kept awake by the Person's hand (#3074; ADR 0097, "By
 * hand"): `awake-until` in its `machine.toml`, as the window reads and
 * writes it, what it offers and how it says it. Pure, so plain tests
 * cover it.
 */
import { HOUR, wakes } from "@banda/ui/lib/words"
import { dayAt } from "../calls/later-time"

/** Its key in `machine.toml`. */
export const AWAKE_UNTIL = "awake-until"

/** Until when it is kept awake by hand: a time, in Unix milliseconds,
 * until turned off, or not at all. */
export type ByHand = number | "turned-off" | "off"

/** What `said`, the key as the look reads it, says at `now`: a time past,
 * or what is no time, is off, as the engine has it. */
export function byHandOf(said: unknown, now: number): ByHand {
  if (said === "turned-off") return said
  const at = typeof said === "string" ? Date.parse(said) : NaN
  return at > now ? at : "off"
}

/** `by` as the key takes it: none where it is off, which takes the line
 * out. */
export const byHandValue = (by: ByHand): string | null =>
  by === "off" ? null : by === "turned-off" ? by : new Date(by).toISOString()

/** How long the Person can keep it awake from `now`, each by what it is
 * called: 18:00 is today's before it, else tomorrow's. */
export function byHandChoices(now: number): { words: string; by: ByHand }[] {
  const today = dayAt(now, 0, 18, 0)
  return [
    { words: "1 hour", by: now + HOUR },
    now < today
      ? { words: "Until 18:00", by: today }
      : { words: "Until tomorrow 18:00", by: dayAt(now, 1, 18, 0) },
    { words: TURNED_OFF, by: "turned-off" },
  ]
}

const TURNED_OFF = "Until I turn it off"

/** `by` in words, as it stands at `now`. */
export const byHandWords = (by: ByHand, now: number): string =>
  by === "off"
    ? "Off"
    : by === "turned-off"
      ? TURNED_OFF
      : `Until ${wakes(by, now)}`
