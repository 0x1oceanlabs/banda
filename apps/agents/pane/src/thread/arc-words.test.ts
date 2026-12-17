import type { ArcOf } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { awayWords, heardBy } from "./arc-words"

const now = new Date(2026, 11, 17, 18, 0).getTime()

test("an Arc away says since when, and how many messages wait for it, if any", () => {
  const since = new Date(2026, 11, 17, 14, 2).getTime()
  expect(awayWords("devbox arc", since, 3, now)).toBe(
    "devbox arc away since 14:02 · 3 waiting"
  )
  expect(awayWords("devbox arc", since, 0, now)).toBe(
    "devbox arc away since 14:02"
  )
  // Never heard by this window, as one restored with its machine away.
  expect(awayWords("devbox arc", undefined, 1, now)).toBe(
    "devbox arc is away · 1 waiting"
  )
})

test("an Arc hears the Projects it names, every one, or none asleep; one the engine does not tell of, no one knows", () => {
  const arcs = [
    { task: "one", project: "p", hears: ["p", "q"] },
    { task: "all", project: "p" },
    { task: "main", project: "p", main: true, asleep: true },
  ] as unknown as ArcOf[]
  expect(heardBy(arcs, "one")).toEqual(["p", "q"])
  expect(heardBy(arcs, "all")).toBeNull()
  expect(heardBy(arcs, "main")).toEqual([])
  expect(heardBy(arcs, "gone")).toBeUndefined()
})
