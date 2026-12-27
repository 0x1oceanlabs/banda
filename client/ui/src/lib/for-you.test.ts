import { expect, test } from "vitest"
import type { ProjectId } from "@banda/contract"
import type { Started } from "../hooks/use-item"
import type { Listed, Need } from "../pane"
import { forYou } from "./for-you"

const ask = (id: string, at: number): Need => ({
  id,
  item: id,
  words: `Question ${id}`,
  at,
})
const step = (index: number, item?: string): Need => ({
  id: `step:${index}`,
  ...(item && { item }),
  words: `Step ${index}`,
  step: true,
  under: "Look at it",
})
const NOW = 1_000_000
const led = (
  id: string,
  needs: Need[],
  more: Partial<Listed> = {}
): Started => ({
  project: "p" as ProjectId,
  listed: { id, title: `Task ${id}`, needs, ...more } as Listed,
})

test("an Arc's own Questions, a led Task's and a waiting step are one list", () => {
  const task = led("t1", [ask("q2", 20)])
  const list = forYou([ask("q1", 30), step(1)], [task], NOW)
  // The Questions the oldest first, whoever asks, then the steps.
  expect(list.map(({ id }) => id)).toEqual(["q2", "q1", "step:1"])
  expect(list[0]!.task).toBe(task)
  expect(list[1]!.task).toBeUndefined()
})

test("a Question is counted once, though two list it", () => {
  // One the Arc holds itself and a led Task lists too, and one two led
  // Tasks list.
  const list = forYou(
    [ask("q1", 10)],
    [led("t1", [ask("q1", 10), ask("q2", 20)]), led("t2", [ask("q2", 20)])],
    NOW
  )
  expect(list.map(({ id }) => id)).toEqual(["q1", "q2"])
  expect(list[1]!.task?.listed.id).toBe("t1")
})

test("a step that waits at a Question in the list is that Question", () => {
  const list = forYou([ask("q1", 10), step(0, "q1"), step(2, "m9")], [], NOW)
  expect(list.map(({ id }) => id)).toEqual(["q1", "step:2"])
})

test("a led Task's waiting steps are its own, not its Arc's", () => {
  expect(forYou(undefined, [led("t1", [step(0)])], NOW)).toEqual([])
})

test("an answered Question leaves the list as its Task lists it no more", () => {
  const before = forYou([], [led("t1", [ask("q1", 10)])], NOW)
  const after = forYou([], [led("t1", [])], NOW)
  expect([before.length, after.length]).toEqual([1, 0])
})

test("what a Task put off asks waits for no one until it wakes", () => {
  const off = led("t1", [ask("q1", 10)], {
    later: { at: NOW - 10, until: NOW + 60_000 },
  })
  expect(forYou([], [off], NOW)).toEqual([])
  expect(forYou([], [off], NOW + 60_000).map(({ id }) => id)).toEqual(["q1"])
})
