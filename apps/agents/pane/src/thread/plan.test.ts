import type { TaskStep } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { around, progress } from "./plan"

const step = (state: TaskStep["state"]): TaskStep => ({ text: "A step", state })

test("no Plan has no count", () => {
  expect(progress(undefined)).toBeNull()
  expect(progress([])).toBeNull()
})

test("a Plan counts its steps done, and says when one waits for the Person", () => {
  const plan = [
    step("done"),
    step("done"),
    step("in_progress"),
    step("pending"),
  ]
  // It says the step done now too, for where one line stands for it.
  const far = { done: 2, of: 4, waits: false, doing: "A step" }
  expect(progress(plan)).toEqual(far)
  expect(progress([...plan, step("waits")])).toEqual({
    ...far,
    of: 5,
    waits: true,
  })
  expect(progress([step("done"), step("pending")])).toEqual({
    done: 1,
    of: 2,
    waits: false,
  })
})

test("a long Plan shows the steps about the one done now, and counts the rest", () => {
  const plan = (done: number, pending: number, now = step("in_progress")) => [
    ...Array.from({ length: done }, () => step("done")),
    now,
    ...Array.from({ length: pending }, () => step("pending")),
  ]
  const sums = (steps: TaskStep[]) => {
    const { before, done, steps: shown, after } = around(steps, 5)
    return [before, done, shown.map(({ state }) => state), after]
  }
  const doing = ["done", "done", "in_progress", "pending", "pending"]
  expect(sums(plan(6, 5))).toEqual([4, true, doing, 3])
  expect(sums(plan(2, 2))).toEqual([0, true, doing, 0])
  // Near an end it still shows as many.
  expect(sums(plan(0, 7))[3]).toBe(3)
  expect(sums(plan(7, 0))[0]).toBe(3)
  expect(sums(plan(7, 0))[2]).toContain("in_progress")
  // With none done now it is the next that is shown; all done, the last.
  expect(sums(plan(6, 4, step("done")))[2]).toContain("pending")
  expect(sums(plan(8, 0, step("done")))[3]).toBe(0)
  expect(around(plan(6, 5)).steps).toHaveLength(12)
})
