import { expect, test } from "vitest"
import type { TabSpot } from "../tiling/card"
import {
  closedKey,
  comesBackFirst,
  DETAILS_TAB,
  detailsAt,
  spotBefore,
  spotKept,
  tabDropped,
} from "./details"

test("the details' tab stands first until it is carried, and never past the last Pane (#5717)", () => {
  expect(detailsAt(undefined, ["a", "b", "c"])).toBe(0)
  expect(detailsAt(spotBefore(["a", "b", "c"], 2), ["a", "b", "c"])).toBe(2)
  // Carried last, and a Pane closed since: it is the last still.
  expect(detailsAt(spotBefore(["a", "b", "c"], 3), ["b"])).toBe(1)
  expect(detailsAt(spotBefore([], 0), [])).toBe(0)
})

test("the details' tab keeps the Pane it was put before as others come, go and move (#5717)", () => {
  const spot = spotBefore(["files", "terminal"], 1)
  // The Pane before it closed: it does not jump past its neighbour.
  expect(detailsAt(spot, ["terminal"])).toBe(0)
  // One opened last, and one moved before both.
  expect(detailsAt(spot, ["files", "terminal", "diff"])).toBe(1)
  expect(detailsAt(spot, ["diff", "files", "terminal"])).toBe(2)
  // Its neighbour closed: it stays where it stood, after the first.
  expect(detailsAt(spot, ["files"])).toBe(1)
  expect(detailsAt(spot, ["files", "diff"])).toBe(1)
})

test("a Pane's tab dropped among tabs that hold the details' one goes where the hand put it among the Panes, and the details' tab keeps its neighbours (#5717)", () => {
  const row = (at: number): TabSpot => ({ tile: 0, at })
  // [D, a, b]: b before D is the first Pane, and D follows it.
  expect(tabDropped(["a", "b"], 0, "b", row(0))).toEqual({
    to: row(0),
    details: { at: 1, before: "a" },
  })
  // [a, D, b]: a past the last is the last Pane, D first.
  expect(tabDropped(["a", "b"], 1, "a", row(2))).toEqual({
    to: row(1),
    details: { at: 0, before: "b" },
  })
  // [D, a, b]: a after b, D stays first.
  expect(tabDropped(["a", "b"], 0, "a", row(2))).toEqual({
    to: row(1),
    details: { at: 0, before: "b" },
  })
  // [a, b, D]: a tab from the lower tile, dropped first.
  expect(tabDropped(["a", "b"], 2, "c", row(0))).toEqual({
    to: row(0),
    details: { at: 3 },
  })
  // [a, D, b]: a leaves the row for the other tile: D is first.
  expect(tabDropped(["a", "b"], 1, "a", "below")).toEqual({
    to: "below",
    details: { at: 0, before: "b" },
  })
  // b leaves it: D stays after a.
  expect(tabDropped(["a", "b"], 1, "b", { tile: 1, at: 0 })).toEqual({
    to: { tile: 1, at: 0 },
    details: { at: 1 },
  })
})

test("the details' own tab let go takes the place before the Pane there, and outside its row stays (#5717)", () => {
  expect(tabDropped(["a", "b"], 0, DETAILS_TAB, { tile: 0, at: 1 })).toEqual({
    details: { at: 1, before: "b" },
  })
  expect(tabDropped(["a", "b"], 0, DETAILS_TAB, { tile: 0, at: 2 })).toEqual({
    details: { at: 2 },
  })
  expect(tabDropped(["a", "b"], 0, DETAILS_TAB, "below")).toEqual({})
  expect(tabDropped(["a"], 0, DETAILS_TAB, { tile: 1, at: 0 })).toEqual({})
})

test("a spot the Thread kept is read as a stranger's (#5717)", () => {
  expect(spotKept({ at: 1, before: "b" })).toEqual({ at: 1, before: "b" })
  expect(spotKept({ at: 2 })).toEqual({ at: 2 })
  for (const not of [undefined, null, 1, "1", {}, { at: -1 }, { at: 0.5 }])
    expect(spotKept(not)).toBeUndefined()
})

test("the details' tab a hand closed comes back first, until a Pane is closed after it (#5717)", () => {
  const files = closedKey({ group: "g", kind: "files", args: {} })
  const terminal = closedKey({ group: "g", kind: "terminal", args: {} })
  // Never closed: the key is the Panes' alone.
  expect(comesBackFirst(undefined, files)).toBe(false)
  // Closed with nothing closed before it, and after Files.
  expect(comesBackFirst(closedKey(undefined), closedKey(undefined))).toBe(true)
  expect(comesBackFirst(files, files)).toBe(true)
  // A Pane closed after it goes first; that one back, the tab is next.
  expect(comesBackFirst(files, terminal)).toBe(false)
  expect(comesBackFirst(files, closedKey(undefined))).toBe(true)
})
