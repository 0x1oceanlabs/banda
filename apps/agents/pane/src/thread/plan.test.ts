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
  expect(progress(plan)).toEqual({ done: 2, of: 4, waits: false })
  expect(progress([...plan, step("waits")])).toEqual({
    done: 2,
    of: 5,
    waits: true,
  })
})
