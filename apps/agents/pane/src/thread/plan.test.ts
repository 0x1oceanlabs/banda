import type { TaskStep } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { progress } from "./plan"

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
