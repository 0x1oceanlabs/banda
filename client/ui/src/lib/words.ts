/** Plain words a Pane shows. */
import { dayOf } from "@banda/core"
import { Lost, Refused, Unreachable } from "@banda/contract"

/**
 * What went wrong with an act, for a Person to read. `what` names the act,
 * as its button says it ("Stop") or as the Person would ("your answer").
 * A machine the Window does not reach is named (ADR 0095, decision 7), in
 * the words its pill says: "arc is away: Stop was not sent."; one that
 * went as the act was on its way, "arc went away; Stop may have gone
 * through." (ADR 0082, decision 16). This machine's engine lost for a
 * moment, as it restarts, says so the same way (ADR 0106, law 4).
 */
export function problem(error: unknown, what?: string): string {
  if (error instanceof Refused) return error.refusal.message
  if (error instanceof Unreachable) return unreachable(error, what)
  if (error instanceof Lost)
    return error.may_have_run
      ? `Banda lost its engine for a moment; ${what ?? "it"} may have gone through.`
      : "Banda lost its engine for a moment. Try again."
  return "Something went wrong. Try again."
}

function unreachable(
  { message, machine, may_have_run }: Unreachable,
  what: string | undefined
): string {
  if (may_have_run)
    return `${machine} went away; ${what ?? "it"} may have gone through.`
  const sent = what === undefined ? "nothing was sent" : `${what} was not sent`
  return `${message}: ${sent}.`
}

export const MINUTE = 60_000
export const HOUR = 60 * MINUTE
export const DAY = 24 * HOUR

/** The steps a card's time takes past "now", its whole first minute
 * (ADR 0098, decision 8, as amended): under each bound it counts whole
 * `unit`s, short by its letter, in full by its word. */
const STEPS = [
  { below: HOUR, unit: MINUTE, letter: "m", word: "minute" },
  { below: DAY, unit: HOUR, letter: "h", word: "hour" },
  { below: 7 * DAY, unit: DAY, letter: "d", word: "day" },
] as const

/** How long ago a moment was, by a card's steps: "now" or a count of
 * one step; past a week, a date. */
export type Ago =
  | { kind: "now" }
  | { kind: "count"; count: number; letter: string; word: string }
  | { kind: "date"; thisYear: boolean }

/** How long ago `at` was at `now`, by a card's steps. A moment yet to
 * come, by another machine's clock, is "now". */
export function agoOf(at: number, now: number): Ago {
  const passed = Math.max(0, now - at)
  if (passed < MINUTE) return { kind: "now" }
  for (const { below, unit, letter, word } of STEPS)
    if (passed < below)
      return { kind: "count", count: Math.floor(passed / unit), letter, word }
  const thisYear = new Date(at).getFullYear() === new Date(now).getFullYear()
  return { kind: "date", thisYear }
}

/** A card's day past a week, and its month and year past this year's.
 * Made once: a formatter with options is built anew on each call. */
const THIS_YEAR = new Intl.DateTimeFormat("en-US", {
  month: "short",
  day: "numeric",
})
const OTHER_YEAR = new Intl.DateTimeFormat("en-US", {
  month: "short",
  year: "numeric",
})

/**
 * How long ago `at` (ms since the epoch) was, short and still, as a card
 * says it (ADR 0098, decision 8, as amended): "now" for the whole first
 * minute, then by minutes, hours and days, so a label changes seldom and
 * once a minute is often enough to draw it; past a week, the day, and its
 * year when that was another: "14m", "2h", "3d", "Mar 3", "Mar 2025".
 * In English, as all of Banda's words are.
 */
export function short(at: number, now = Date.now()): string {
  const ago = agoOf(at, now)
  switch (ago.kind) {
    case "now":
      return "now"
    case "count":
      return `${ago.count}${ago.letter}`
    case "date":
      return (ago.thisYear ? THIS_YEAR : OTHER_YEAR).format(at)
  }
}

/** How long ago `at` (ms since the epoch) was, in a few letters, as
 * `short` says it, "now" for the whole first minute. */
export const ago = short

/** How long until `at` (ms since the epoch), rounded up, in a few
 * letters: "45m", "3h", "2d". */
export function left(at: number, now = Date.now()): string {
  const rest = at - now
  if (rest <= 0) return "now"
  // Rounded up, a minute short of an hour reads as the hour.
  const minutes = Math.ceil(rest / MINUTE)
  if (minutes < 60) return `${minutes}m`
  const hours = Math.ceil(rest / HOUR)
  if (hours < 24) return `${hours}h`
  return `${Math.ceil(rest / DAY)}d`
}

const WEEKDAY = new Intl.DateTimeFormat("en-US", { weekday: "short" })

/** The day `days` after `now`'s, at `hour:minute`, by the local clock. */
export function dayAt(now: number, days: number, hour: number, minute: number) {
  const at = new Date(now)
  at.setDate(at.getDate() + days)
  at.setHours(hour, minute, 0, 0)
  return at.getTime()
}

/** `at`'s hour and minute on 24 hours, with no leading zero: "18:30",
 * "9:00". */
export function hourOf(at: number): string {
  const when = new Date(at)
  return `${when.getHours()}:${String(when.getMinutes()).padStart(2, "0")}`
}

/** `at`'s day, past this week: "Mar 3". */
export function monthDay(at: number): string {
  return THIS_YEAR.format(at)
}

/** The day `at` is on, as a column of them says it: its hour today,
 * "18:30"; its weekday within the week, "Tue"; further, "Mar 3". */
export function dayWords(at: number, now = Date.now()): string {
  const on = dayOf(at, now)
  if (on === "date") return monthDay(at)
  return on === "today" ? hourOf(at) : WEEKDAY.format(at)
}

/**
 * When something put off wakes, as a card says it (ADR 0098, decision 8):
 * its hour today, "18:30"; its weekday too within the week, "Tue 9:00";
 * further, its day, "Mar 3". On 24 hours and in English whatever the
 * system's, so it stays as short as a card's right has room for.
 */
export function wakes(at: number, now = Date.now()): string {
  const day = dayWords(at, now)
  return dayOf(at, now) === "week" ? `${day} ${hourOf(at)}` : day
}

/** `at` in full, for a tooltip. */
export function fullDate(at: number): string {
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "full",
    timeStyle: "short",
  }).format(at)
}

/** A file's size: "16 KB", "4.2 MB", "184 MB", "1.3 GB"; one digit after
 * the point below ten. */
export function bytes(size: number): string {
  if (size === 1) return "1 byte"
  let at = 0
  let shown = size
  // What rounds to 1000 shows in the next unit: "1.0 MB", never "1000 KB".
  while (shown >= 999.5 && at < UNITS.length - 1) {
    shown /= 1000
    at += 1
  }
  const digits = at > 0 && shown < 9.95 ? 1 : 0
  return `${shown.toFixed(digits)} ${UNITS[at]}`
}

/** `bytes`' units, a thousand apart. */
const UNITS = ["bytes", "KB", "MB", "GB", "TB"]

/** How long `ms` took: "12s", "1m 05s", "2h 03m". */
export function duration(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000))
  if (seconds < 60) return `${seconds}s`
  const minutes = Math.floor(seconds / 60)
  const pad = (n: number) => String(n).padStart(2, "0")
  if (minutes < 60) return `${minutes}m ${pad(seconds % 60)}s`
  return `${Math.floor(minutes / 60)}h ${pad(minutes % 60)}m`
}

const LIST = new Intl.ListFormat("en-GB", { type: "conjunction" })

/** Machines as one reads them in a row: "arc, devbox and this Mac". */
export const named = (names: readonly string[]): string => LIST.format(names)

/** `named`, each name a part of its own, for a line that draws the names
 * apart from the words between them. */
export const namedParts = (
  names: readonly string[]
): (string | { name: string })[] =>
  LIST.formatToParts(names).map((part) =>
    part.type === "element" ? { name: part.value } : part.value
  )
