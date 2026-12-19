import { expect, test } from "vitest"
import { inSight, keyedIn, keyedOf, onceEach, pointedIn } from "./in-view"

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

test("the tall exception never hides the head of a Question that fits (#4499)", () => {
  const chat = { top: 77, bottom: 413 }
  // Its last 185 px fill more than half of the chat, but all 290 fit.
  expect(inSight({ top: -28, bottom: 262 }, chat)).toBe(false)
  expect(inSight({ top: 75, bottom: 411 }, chat)).toBe(false)
  expect(inSight({ top: 77, bottom: 413 }, chat)).toBe(true)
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
  const at = (question: string) => ({
    question,
    who: "Release 2.4",
    words: "Ship it?",
    at: 1,
  })
  const pointing = new Map([
    ["e3", at("p/b")],
    ["e1", at("p/a")],
    ["e2", at("p/a")],
    // An entry the Thread no longer holds.
    ["gone", at("p/c")],
  ])
  const pointed = pointedIn(items, pointing)
  expect(pointed.map(({ id }) => id)).toEqual(["e1", "e2", "e3"])
  expect(onceEach(pointed).map(({ id }) => id)).toEqual(["e1", "e3"])
  expect(pointedIn(items, new Map())).toEqual([])
})

test("a pointed card takes the keys only in sight and keyed, never for another", () => {
  const own = [{ id: "q" }]
  const pointed = [{ id: "e1" }, { id: "e2" }]
  // Out of sight, it takes none: Enter answers nothing.
  expect(keyedIn([], pointed, new Set(), undefined)).toBeUndefined()
  // The Thread's own in sight comes first; the pointed one in sight too is
  // not keyed.
  expect(keyedIn(own, pointed, new Set(["q", "e1"]), undefined)).toBe("q")
  // In sight alone, it is.
  expect(keyedIn(own, pointed, new Set(["e2"]), undefined)).toBe("e2")
  // The focus in one scrolled away: no other answers for it.
  expect(keyedIn(own, pointed, new Set(["q", "e2"]), "e1")).toBeUndefined()
  // The focus in one in sight: it, before the Thread's own.
  expect(keyedIn(own, pointed, new Set(["q", "e2"]), "e2")).toBe("e2")
})
