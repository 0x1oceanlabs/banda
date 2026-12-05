import { expect, test } from "vitest"
import { stepTo } from "./Minimap"

test("a step back goes to the last message above the view's top, a step on to the first below it", () => {
  // The second message stands at the top.
  const tops = [-900, 16, 400, 1300]
  expect(stepTo(tops, -1)).toBe(0)
  expect(stepTo(tops, 1)).toBe(2)
  // Between two: back is the one just passed.
  expect(stepTo([-900, -200, 400], -1)).toBe(1)
  expect(stepTo([-900, -200, 400], 1)).toBe(2)
})

test("there is no step past the first message or the last", () => {
  expect(stepTo([0, 400], -1)).toBeUndefined()
  expect(stepTo([-400, 16], 1)).toBeUndefined()
  expect(stepTo([], 1)).toBeUndefined()
})
