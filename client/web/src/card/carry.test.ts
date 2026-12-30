import { expect, test } from "vitest"
import { type Carry, placeIn, slidesOf } from "./carry"

/** Two rows: three tabs 100, 60 and 80 wide, 4 apart, and one of 90. */
const ROWS: Carry["rows"] = [
  [
    { id: "a", left: 8, width: 100 },
    { id: "b", left: 112, width: 60 },
    { id: "c", left: 176, width: 80 },
  ],
  [{ id: "d", left: 8, width: 90 }],
]
const carried = (entry: string, spot: Carry["spot"]): Carry => ({
  entry,
  spot,
  rows: ROWS,
  splits: false,
})
const drawn = (carry: Carry, tile: number) => {
  const { by, cell } = slidesOf(carry, tile)
  return { by: Object.fromEntries(by), cell }
}

test("a tab stands after every other whose middle it is past", () => {
  expect([0, 141, 143, 300].map((x) => placeIn(ROWS[0], "a", x))).toEqual([
    0, 0, 1, 2,
  ])
  expect([0, 57, 59, 300].map((x) => placeIn(ROWS[0], "c", x))).toEqual([
    0, 0, 1, 2,
  ])
  expect(placeIn([], "a", 40)).toBe(0)
})

test("along its row, the tabs it passes take its place, and its cell is where they left room", () => {
  // Where it was: nothing slides.
  expect(drawn(carried("a", { tile: 0, at: 0 }), 0)).toEqual({
    by: { b: 0, c: 0 },
    cell: { left: 8, width: 100 },
  })
  expect(drawn(carried("a", { tile: 0, at: 1 }), 0)).toEqual({
    by: { b: -104, c: 0 },
    cell: { left: 72, width: 100 },
  })
  expect(drawn(carried("c", { tile: 0, at: 0 }), 0)).toEqual({
    by: { a: 84, b: 84 },
    cell: { left: 8, width: 80 },
  })
})

test("a Thread beside makes room and stays the last", () => {
  const rows: Carry["rows"] = [
    [
      { id: "a", left: 8, width: 100 },
      { id: "u", left: 112, width: 60, last: true },
    ],
    ROWS[1],
  ]
  expect(placeIn(rows[0], "d", 999)).toBe(1)
  expect(drawn({ ...carried("d", { tile: 0, at: 1 }), rows }, 0)).toEqual({
    by: { a: 0, u: 104 },
    cell: { left: 112, width: 100 },
  })
})

test("over the other row its own closes up and that one makes room as wide as its tabs; below and past the panel only its own closes", () => {
  const over = carried("b", { tile: 1, at: 0 })
  expect(drawn(over, 0)).toEqual({ by: { a: 0, c: -64 }, cell: undefined })
  expect(drawn(over, 1)).toEqual({
    by: { d: 94 },
    cell: { left: 8, width: 90 },
  })
  expect(drawn(carried("b", { tile: 1, at: 1 }), 1).cell).toEqual({
    left: 102,
    width: 90,
  })
  for (const spot of ["below", undefined] as const)
    expect(drawn(carried("b", spot), 0)).toEqual({
      by: { a: 0, c: -64 },
      cell: undefined,
    })
})
