import { expect, test } from "vitest"
import { isNumber, numericColumns, valueOf } from "./number-columns"

test("a number is told as a table writes one, with its sign of money or its share", () => {
  for (const [cell, value] of [
    ["-1,200.5", -1200.5],
    ["−3", -3],
    ["1 200", 1200],
    ["3e8", 3e8],
    [".5", 0.5],
    ["12%", 12],
    ["$7.40", 7.4],
    ["90 ₽", 90],
  ] as const) {
    expect(isNumber(cell), cell).toBe(true)
    expect(valueOf(cell), cell).toBe(value)
  }
  for (const cell of ["", "-", "1.2.3", "$48/mo", "4 of 5", "12 30", "#63"])
    expect(isNumber(cell), cell).toBe(false)
})

test("a column of numbers may have cells with none, and its head's words do not count", () => {
  const rows = [
    ["id", "name", "price", "left", "none"],
    ["1", "a", "1,200.50", "—", "-"],
    ["22", "b", "-3e2", "4", ""],
  ]
  expect(numericColumns(rows)).toEqual([true, false, true, true, false])
  expect(numericColumns([["a"], ["1.2.3"]])).toEqual([false])
})
