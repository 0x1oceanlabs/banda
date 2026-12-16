import { expect, test } from "vitest"
import { inSight, keyedOf } from "./in-view"

const view = { top: 100, bottom: 700 }

test("a card wholly in the view is in sight, one it cuts is not", () => {
  expect(inSight({ top: 100, bottom: 300 }, view)).toBe(true)
  expect(inSight({ top: 500.4, bottom: 700.4 }, view)).toBe(true)
  // Its question, or its answers, are past an edge.
  expect(inSight({ top: 60, bottom: 260 }, view)).toBe(false)
  expect(inSight({ top: 600, bottom: 800 }, view)).toBe(false)
  expect(inSight({ top: 800, bottom: 1000 }, view)).toBe(false)
  // One not laid out has no height.
  expect(inSight({ top: 200, bottom: 200 }, view)).toBe(false)
})

test("a card taller than the view is in sight with its answers and most of the view", () => {
  expect(inSight({ top: -400, bottom: 650 }, view)).toBe(true)
  expect(inSight({ top: -400, bottom: 350 }, view)).toBe(false)
  // Its answers are below.
  expect(inSight({ top: 120, bottom: 900 }, view)).toBe(false)
})

test("the keys answer the focused Question in sight, or else the first", () => {
  const open = [{ id: "a" }, { id: "b" }, { id: "c" }]
  const both = new Set(["b", "c"])
  expect(keyedOf(open, both, undefined)?.id).toBe("b")
  expect(keyedOf(open, both, "c")?.id).toBe("c")
  // The focus may stay in one scrolled away: no key answers it, and none
  // answers another for it.
  expect(keyedOf(open, both, "a")).toBeUndefined()
  expect(keyedOf(open, new Set(), "a")).toBeUndefined()
  // Answered, it is open no more, and holds the keys from no other.
  expect(keyedOf(open, both, "gone")?.id).toBe("b")
  expect(keyedOf([], both, "b")).toBeUndefined()
})
