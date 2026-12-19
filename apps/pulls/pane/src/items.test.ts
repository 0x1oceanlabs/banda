import { expect, test } from "vitest"
import type { Pull } from "@banda/contract/pulls"
import type { Listed } from "@banda/ui/pane"
import { headOf, rowOf } from "./details"
import { itemsOf, threadsIn } from "./items"

const pane = { kind: "agents.task", args: {} }

/** A pull request of `o/r`, linked to `threads`, read with its checks
 * running. */
function pull(number: number, threads: string[], updated = 1): Pull {
  return {
    host: "github.com",
    repo: "o/r",
    number,
    url: `https://github.com/o/r/pull/${number}`,
    tasks: threads,
    owner: threads[0]!,
    by: "agent",
    auto_fix: true,
    snapshot: {
      state: "open",
      draft: false,
      title: `feat: ${number}`,
      head: `feat/${number}`,
      commit: "",
      base: "main",
      checks: "running",
      counted: { passed: 1, failed: 0, running: 2, total: 3 },
      asked_of_you: false,
      conflicts: false,
      auto_merge: false,
      additions: 3,
      deletions: 1,
      updated_at: updated,
      synced_at: updated,
    },
    need: "running",
    turn: "waiting",
  }
}

const thread = (id: string, agent: string): Listed => ({
  id,
  title: id,
  mark: "done",
  changed: 1,
  agent,
  pane: { ...pane, args: { thread: id } },
})

test("each Thread's pull requests are one item on its Agent, in the engine's order, with no mark that calls", () => {
  const first = pull(1061, ["t1"], 5)
  const shared = pull(1062, ["t1", "t2"], 9)
  const threads = threadsIn([thread("t1", "a1"), thread("t2", "a2")])
  expect(itemsOf({ pulls: [shared, first] }, threads)).toEqual([
    {
      id: "pulls:t1",
      title: "#1062, #1061",
      mark: "rest",
      changed: 9,
      on: "a1",
      pane: { ...pane, args: { thread: "t1" } },
      pulls: [shared, first],
    },
    {
      id: "pulls:t2",
      title: "#1062",
      mark: "rest",
      changed: 9,
      on: "a2",
      pane: { ...pane, args: { thread: "t2" } },
      pulls: [shared],
    },
  ])
})

test("a Thread that links none, or that the window does not list, has no item", () => {
  const threads = threadsIn([thread("t1", "a1")])
  expect(itemsOf({ pulls: [] }, threads)).toEqual([])
  expect(itemsOf({ pulls: [pull(7, ["gone"])] }, threads)).toEqual([])
  // One not read yet changed at no time the engine knows.
  const unread = { ...pull(8, ["t1"]), snapshot: undefined }
  expect(itemsOf({ pulls: [unread] }, threads)[0]?.changed).toBe(0)
})

test("the Threads are the items an Agent works in", () => {
  const plain: Listed = { id: "x", title: "x", mark: "rest", changed: 1, pane }
  expect(threadsIn([thread("t1", "a1"), plain])).toEqual([
    { id: "t1", agent: "a1", pane: { ...pane, args: { thread: "t1" } } },
  ])
})

test("a Task's pull requests come to a few words: how the one stands, or how many are open, else how they landed (#2742, row 47)", () => {
  const as = (number: number, snapshot?: Partial<Pull["snapshot"]>): Pull => {
    const one = pull(number, ["t1"])
    return { ...one, snapshot: { ...one.snapshot!, ...snapshot } }
  }
  const unread: Pull = { ...pull(9, ["t1"]), snapshot: undefined }
  expect(headOf([as(41)], false).sum).toBe("2 running")
  expect(headOf([as(41)], true).sum).toBe("#41 · 2 running")
  expect(headOf([as(41, { state: "merged" })], true).sum).toBe("#41 · merged")
  const none = { passed: 0, failed: 0, running: 0, total: 0 }
  const empty = { checks: undefined, counted: none }
  expect(headOf([as(41, empty)], false).sum).toBe("No checks")
  expect(headOf([as(41, { ...empty, checks_due: 100 })], false).sum).toBe(
    "Awaiting checks"
  )
  expect(
    headOf(
      [as(41, { checks: undefined, counted: { ...none, total: 2 } })],
      false
    ).sum
  ).toBe("Checks skipped")
  expect(headOf([unread], false).sum).toBe("")
  expect(headOf([unread], true).sum).toBe("#9")
  const failed = as(1, {
    checks: "failing",
    counted: { passed: 0, failed: 2, running: 0, total: 2 },
  })
  expect(headOf([failed], false).sum).toBe("2 failed")
  const several = [
    failed,
    unread,
    as(3, { state: "merged", checks: "failing" }),
  ]
  expect(headOf(several, false).sum).toBe("2 open")
  expect(headOf(several, true)).toEqual({
    name: "Pull requests",
    sum: "2 open · 1 failed",
    spoken: ", #1 checks failed",
  })
  expect(headOf(several, false).spoken).toBeUndefined()
  expect(rowOf(unread).words).toBe("#9 · Open beside the Task")
  expect(rowOf(as(3, { state: "merged", checks: "failing" })).words).toBe(
    "feat: 3 · #3 · merged · Open beside the Task"
  )
  expect(rowOf(as(41, { checks: "passing" })).words).toContain("checks passed")
  expect(
    headOf(
      [
        as(1, { state: "merged" }),
        as(2, { state: "closed" }),
        as(3, { state: "merged" }),
      ],
      true
    ).sum
  ).toBe("2 merged, 1 closed")
})

test("a row says whose turn the engine gave it only when needed", () => {
  const pr = pull(1, ["t1"])
  expect(rowOf(pr).step).toBeUndefined()
  expect(rowOf({ ...pr, need: "ready", turn: "person" }).step).toBeUndefined()
  expect(rowOf({ ...pr, need: "failing", turn: "agent" }).step).toBe(
    "Agent’s turn"
  )
  expect(rowOf({ ...pr, need: "failing", turn: "person" }).step).toBe(
    "Your turn"
  )
  expect(rowOf({ ...pr, need: "review", turn: "person" }).step).toBe(
    "Your review"
  )
  expect(rowOf({ ...pr, need: "review" }).step).toBe("Review")
  expect(rowOf({ ...pr, need: "conflicts" }).step).toBe("Conflict")
  expect(rowOf({ ...pr, need: "changes" }).step).toBe("Needs edits")
})
