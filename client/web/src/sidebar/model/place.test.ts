import type { ProjectSummary } from "@banda/contract"
import type { Listed } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { inPlace, placeAt } from "./place"
import type { Row } from "./rows"

/** What an engine keeps: hex digits, the last not the lowest. */
const STANDS = /^[0-9a-f]{0,999}[1-9a-f]$/
const NOW = Date.UTC(2026, 11, 29)
const hex = (at: number) => at.toString(16).padStart(12, "0")

/** The Arc of a Task made at `at`, the `n`th of them; at `place`, or of
 * an engine from before. */
const arc = (n: number, place?: string, at = NOW - 1000 + n): Row => {
  const id = hex(at) + "7000" + "8000" + n.toString(16).padStart(12, "0")
  return {
    project: {} as ProjectSummary,
    listed: {
      id: id.replace(/^(.{8})(.{4})(.{4})(.{4})/, "$1-$2-$3-$4-"),
      arc: { ...(place && { place }) },
    } as Listed,
    stand: "open",
  }
}
const made = (n: number, at = NOW - 1000 + n) =>
  arc(n, `${hex(at)}${n.toString(16).padStart(12, "0")}8`, at)
const ids = (rows: readonly Row[]) => rows.map(({ listed }) => listed.id)

/** `row` dropped among `rows` with `at` of the others before it: how they
 * stand then, as the list reads them. */
function drop(rows: readonly Row[], row: Row, at: number, now = NOW): Row[] {
  const others = rows.filter((one) => one !== row)
  const place = placeAt(row, others, at, now)
  expect(place).toMatch(STANDS)
  const put = { ...row, listed: { ...row.listed, arc: { place } } }
  const after = inPlace([...others, put])
  expect(ids(after)).toEqual(
    ids([...others.slice(0, at), put, ...others.slice(at)])
  )
  return after
}

test("an Arc dropped anywhere stands there, and no other's place changes: between two, above the first and below the last", () => {
  const rows = inPlace([made(1), made(2), made(3), made(4)])
  for (const row of rows) for (const at of [0, 1, 2, 3]) drop(rows, row, at)
})

test("there is room for many dropped into one gap, above the first and below the last (ADR 0227)", () => {
  for (const at of [0, 1, 3]) {
    let rows = inPlace([made(1), made(2), made(3), made(4)])
    // Two that take turns, so each lands beside the other.
    for (let i = 0; i < 400; i++) rows = drop(rows, rows.at(at ? 0 : -1)!, at)
  }
})

test("above the one that was main at the update there is room, and one made later comes after one dropped last", () => {
  // What the update gives it: the moment 0, then its ID.
  const main = arc(9, `${"0".repeat(12)}000000000009` + "8")
  let rows = inPlace([main, made(1), made(2)])
  expect(rows[0]).toBe(main)
  for (let i = 0; i < 50; i++) rows = drop(rows, rows.at(-1)!, 0)
  rows = drop(rows, rows[0]!, 2)
  const later = made(5, NOW + 1)
  expect(inPlace([later, ...rows]).at(-1)).toBe(later)
})

test("one dropped between two in one place goes after both, and two dropped into one gap at once never meet", () => {
  const [a, b, c, d] = [arc(1, "28"), arc(2, "28"), arc(3, "48"), arc(4, "18")]
  const between = placeAt(d, [a, b, c], 1, NOW)
  expect(between > "28" && between < "48").toBe(true)
  expect(placeAt(arc(5), [a, c], 1, NOW)).not.toBe(
    placeAt(arc(6), [a, c], 1, NOW)
  )
})

test("an Arc of an engine from before stands by when its Task was made, and others are dropped around it", () => {
  const old = arc(2)
  const rows = inPlace([made(3), old, made(1)])
  expect(rows[1]).toBe(old)
  drop(rows, rows[2]!, 1)
  drop(rows, rows[0]!, 1)
})
