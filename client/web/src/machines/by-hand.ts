/**
 * This machine kept awake by the Person's hand (#3074; ADR 0097, "By
 * hand"): `awake-until` in its `machine.toml`, as the window reads and
 * writes it, what it offers and how it says it. Pure, so plain tests
 * cover it.
 */
import type { AwakeWhy } from "@banda/contract/machines"
import { agentsWork } from "@banda/core"
import { HOUR, wakes } from "@banda/ui/lib/words"
import { dayAt } from "../calls/later-time"

/** Its key in `machine.toml`. */
export const AWAKE_UNTIL = "awake-until"

/** A time as the engine takes it, to the minute at least, with its
 * offset: "2026-12-17T18:00:00Z", "2026-12-17T18:00:00+01:00". */
const RFC_3339 = /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:\d\d)$/i

/** Until when it is kept awake by hand: a time, in Unix milliseconds,
 * until turned off, or not at all. */
export type ByHand = number | "turned-off" | "off"

/** What `said`, the key as the look reads it, says at `now`: a time past,
 * or what is no time, is off, as the engine has it. */
export function byHandOf(said: unknown, now: number): ByHand {
  if (said === "turned-off") return said
  // Only a time the engine reads too: RFC 3339, with its offset.
  const at =
    typeof said === "string" && RFC_3339.test(said) ? Date.parse(said) : NaN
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

/**
 * Why this machine is awake now, as the cup on the Bar says it: kept by
 * the Person's hand (`by`), else as its engine says on `machine.power`
 * (`why`), with how many of its Agents' Turns run (`working`). Its
 * Agents hold it before a hand does (ADR 0097), so with both it says
 * both; a hand its engine says it holds nothing for is none.
 */
export function awakeNowWords(
  by: ByHand,
  why: AwakeWhy | null | undefined,
  working: number | undefined,
  now: number
): string {
  const agents = working ? agentsWork(working) : undefined
  // A hand its engine does not hold, as on Windows, keeps nothing.
  if (by !== "off" && why !== null) {
    const until =
      by === "turned-off" ? "until you turn it off" : `until ${wakes(by, now)}`
    const too = why === "working" && agents ? ` ${agents} too.` : ""
    return `Awake now: you keep it ${until}.${too}`
  }
  switch (why) {
    case "working":
      return agents
        ? `Awake now: ${agents}.`
        : working === undefined
          ? "Awake now: for its Agents."
          : "Awake now: for 10 minutes after the last Turn."
    case "plugged-in":
      return "Awake now: plugged in."
    case "by-hand":
      return "Awake now: kept by hand."
    default:
      return "It sleeps by itself when idle."
  }
}
