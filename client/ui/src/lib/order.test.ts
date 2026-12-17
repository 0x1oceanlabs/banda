import { expect, test } from "vitest"
import { inOrder, movedTo, reordered, sameOrder } from "./order"

const known = ["plan", "git", "pulls"]

test("the file's order, and one new to it after the one it comes after, or first", () => {
  expect(inOrder([], known)).toEqual(known)
  expect(inOrder(["git", "pulls"], known)).toEqual(known)
  expect(inOrder(["pulls", "plan"], known)).toEqual(["pulls", "plan", "git"])
})

test("an id the file names and nothing here has keeps its place", () => {
  const order = inOrder(["vercel", "plan", "git", "sentry"], known)
  expect(order).toEqual(["vercel", "plan", "git", "pulls", "sentry"])
  const drawn = new Set(["git", "plan", "pulls"])
  expect(reordered(order, drawn, ["pulls", "git", "plan"])).toEqual([
    "vercel",
    "pulls",
    "sentry",
    "git",
    "plan",
  ])
})

test("one a Task does not draw keeps its place as the others are moved", () => {
  // A Task with no Plan, whose details are put in another order: the Plan
  // is first still, in the Tasks that have one.
  const order = inOrder([], known)
  expect(reordered(order, new Set(["git", "pulls"]), ["pulls", "git"])).toEqual(
    ["plan", "pulls", "git"]
  )
})

test("one moved goes among the others, and back changes nothing", () => {
  expect(movedTo(known, "pulls", 0)).toEqual(["pulls", "plan", "git"])
  expect(movedTo(known, "plan", 9)).toEqual(["git", "pulls", "plan"])
  expect(sameOrder(movedTo(known, "git", 1), known)).toBe(true)
  expect(sameOrder(movedTo(known, "git", 0), known)).toBe(false)
})
