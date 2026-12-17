import { expect, test } from "vitest"
import { inSight, keyedOf, onceEach, pointedIn } from "./in-view"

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

test("those pointed at wait in the order of their entries, and count each Question once", () => {
  const items = [{ id: "e1" }, { id: "q" }, { id: "e2" }, { id: "e3" }]
  const at = (entry: string, question: string) => ({
    entry,
    question,
    who: "Release 2.4",
    words: "Ship it?",
    at: 1,
  })
  const pointing = new Map([
    ["e3", at("e3", "p/b")],
    ["e1", at("e1", "p/a")],
    ["e2", at("e2", "p/a")],
    // An entry the Thread no longer holds.
    ["gone", at("gone", "p/c")],
  ])
  const pointed = pointedIn(items, pointing)
  expect(pointed.map(({ entry }) => entry)).toEqual(["e1", "e2", "e3"])
  expect(onceEach(pointed).map(({ entry }) => entry)).toEqual(["e1", "e3"])
})
