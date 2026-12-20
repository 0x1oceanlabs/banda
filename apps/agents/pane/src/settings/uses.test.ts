import { expect, test } from "vitest"
import { usesOf, weekStart } from "./uses"

test("this week starts on Monday at midnight, on this computer's clock", () => {
  // Wednesday 2026-11-11, 15:30.
  const wednesday = new Date(2026, 10, 11, 15, 30).getTime()
  expect(weekStart(wednesday)).toBe(new Date(2026, 10, 9).getTime())
  // A Sunday is the end of the week before.
  const sunday = new Date(2026, 10, 15, 9).getTime()
  expect(weekStart(sunday)).toBe(new Date(2026, 10, 9).getTime())
  const monday = new Date(2026, 10, 16).getTime()
  expect(weekStart(monday)).toBe(monday)
})

test("an account's use is summed over the Projects, its latest turn the latest of them", () => {
  const uses = usesOf([
    [
      { harness: "claude", threads: 2, last: 100, turns: 5 },
      { harness: "codex", threads: 0, turns: 0 },
    ],
    [{ harness: "claude", threads: 1, last: 300, turns: 1 }],
    [],
  ])
  expect(uses.get("claude")).toEqual({ threads: 3, last: 300, turns: 6 })
  expect(uses.get("codex")).toEqual({ threads: 0, turns: 0 })
  expect(uses.get("work")).toBeUndefined()
})
