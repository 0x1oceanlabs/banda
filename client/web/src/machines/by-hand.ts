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

/** One of what the Person can pick: `id` stays as its words and its time
 * go on with the clock. */
export type ByHandChoice = { id: string; words: string; by: ByHand }

/** What the Person can pick at `now`: off, an hour, 18:00, tomorrow's once
 * it is past, or until they turn it off; and until when it is kept now,
 * `by`, where that is none of these. So what stands is always one of
 * them. */
export function byHandChoices(by: ByHand, now: number): ByHandChoice[] {
  const today = dayAt(now, 0, 18, 0)
  const choices: ByHandChoice[] = [
    { id: "off", words: "Off", by: "off" },
    { id: "hour", words: "1 hour", by: now + HOUR },
    now < today
      ? { id: "evening", words: "Until 18:00", by: today }
      : {
          id: "evening",
          words: "Until tomorrow 18:00",
          by: dayAt(now, 1, 18, 0),
        },
    { id: "turned-off", words: "Until I turn it off", by: "turned-off" },
  ]
  return choices.some((one) => one.by === by)
    ? choices
    : [...choices, { id: "until", words: `Until ${wakes(+by, now)}`, by }]
}

/** Until when the choice `id` keeps it, from the moment it is picked. */
export const byHandPicked = (id: string | null, by: ByHand, now = Date.now()) =>
  byHandChoices(by, now).find((one) => one.id === id)?.by
