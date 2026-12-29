/**
 * Where an Arc stands among its Person's (ADR 0227, decision 6): each
 * Arc's row has its place, a text of hex digits its engine keeps, and they
 * stand by it, the lowest first. The Window alone lists every machine's,
 * so it works out the place of one dropped among them, and no other Arc's
 * changes. Pure, so plain tests cover it.
 */
import type { Row } from "./rows"

/** What every place ends with, after a part of its Arc's own ID: never
 * the lowest digit, so another always fits before it. */
const LAST = "8"
/** The digits of a moment, in milliseconds, that a place is first of. */
const MOMENT = 12

const hexOf = (row: Row) => row.listed.id.replace(/[^0-9a-f]/g, "")
/** What no other Arc's place ends with, so two made at once, in two
 * windows or on two machines, differ. */
const endOf = (row: Row) => hexOf(row).slice(-12) + LAST

/** The place of `row`, of an engine from before as a new one gives it:
 * the moment the Task was made, which its ID begins with. */
const placeOf = (row: Row): string =>
  row.listed.arc?.place ?? hexOf(row).slice(0, MOMENT) + endOf(row)

const before = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0)

/** `rows` as they stand, two in one place by their IDs. */
export const inPlace = (rows: readonly Row[]): Row[] =>
  rows.toSorted(
    (a, b) => before(placeOf(a), placeOf(b)) || before(a.listed.id, b.listed.id)
  )

/**
 * A text after `a` and before `b`, whatever is written after it; with no
 * `b`, only after `a`. `a` is before `b`, and neither ends in the lowest
 * digit but an empty `a`.
 */
function between(a: string, b: string | undefined): string {
  let text = ""
  for (let i = 0; ; i++) {
    const low = parseInt(a[i] ?? "0", 16)
    const high = b === undefined ? 16 : parseInt(b[i] ?? "0", 16)
    if (high - low > 1)
      return text + (low + Math.floor((high - low) / 2)).toString(16)
    text += low.toString(16)
    // Below `b` from here on, so only `a` bounds what follows.
    if (high > low) b = undefined
  }
}

/** What an Arc dropped after `place`, the last, stands before: any Arc
 * made from `now` on, so a new one still comes last. */
function next(place: string, now: number): string | undefined {
  const at = parseInt(place.slice(0, MOMENT).padEnd(MOMENT, "0"), 16) + 1
  const text = Math.max(at, now).toString(16).padStart(MOMENT, "0")
  return text.length > MOMENT ? undefined : text
}

/**
 * The place of `row` dropped among `others`, the Person's other Arcs as
 * they stand, with `at` of them before it, at `now`. Between two in one
 * place it goes after both, as nothing fits between them.
 */
export function placeAt(
  row: Row,
  others: readonly Row[],
  at: number,
  now: number
): string {
  const places = others.map(placeOf)
  const low = places[at - 1] ?? ""
  const high = places.slice(at).find((place) => place > low)
  return between(low, high ?? next(low, now)) + endOf(row)
}
