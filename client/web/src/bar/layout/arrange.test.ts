import { describe, expect, it } from "vitest"
import { moved, offAfter, same, written } from "./arrange"

const shown = {
  left: ["workspaces.list", "window.flow"],
  center: ["sidebar.counts"],
  right: ["terminal.ports", "harnesses.limits"],
}

describe("a widget moved with Alt", () => {
  it("goes to its part, among the others", () => {
    expect(moved(shown, "harnesses.limits", "left", 0)).toEqual({
      left: ["harnesses.limits", "workspaces.list", "window.flow"],
      center: ["sidebar.counts"],
      right: ["terminal.ports"],
    })
    expect(moved(shown, "terminal.ports", "right", 9).right).toEqual([
      "harnesses.limits",
      "terminal.ports",
    ])
  })

  it("put back where it was changes nothing", () => {
    expect(same(moved(shown, "terminal.ports", "right", 0), shown)).toBe(true)
    expect(same(moved(shown, "terminal.ports", "center", 0), shown)).toBe(false)
  })

  it("writes the shown order, and keeps the ids the bar did not show", () => {
    // The bar draws the workspaces first on the left, though its left
    // names only the Flow.
    const bar = {
      left: ["window.flow"],
      center: ["sidebar.counts"],
      right: ["terminal.ports", "git.branch", "harnesses.limits"],
    }
    const after = moved(shown, "workspaces.list", "center", 1)
    expect(written(bar, shown, after)).toEqual({
      left: ["window.flow"],
      center: ["sidebar.counts", "workspaces.list"],
      // Not shown, the branch stays after the ports it stood after.
      right: ["terminal.ports", "git.branch", "harnesses.limits"],
    })
  })

  it("moves the Flow as any other, from Banda's place after the workspaces", () => {
    // Banda's own [bar] stands as it is shown (ADR 0098, decision 20).
    const before = moved(shown, "window.flow", "left", 0)
    expect(written(shown, shown, before).left).toEqual([
      "window.flow",
      "workspaces.list",
    ])
    const middle = moved(shown, "window.flow", "center", 0)
    expect(written(shown, shown, middle)).toEqual({
      left: ["workspaces.list"],
      center: ["window.flow", "sidebar.counts"],
      right: ["terminal.ports", "harnesses.limits"],
    })
  })

  it("keeps one not shown where it stood, as the Pager in the new window", () => {
    const bar = { ...shown, left: ["workspaces.list", "window.flow"] }
    const drawnNow = { ...shown, left: [] }
    const after = moved(drawnNow, "harnesses.limits", "left", 0)
    expect(written(bar, drawnNow, after)).toEqual({
      left: ["workspaces.list", "window.flow", "harnesses.limits"],
      center: ["sidebar.counts"],
      right: ["terminal.ports"],
    })
  })

  it("leaves out of every list one taken off the bar, and puts one back where it goes", () => {
    const off = { ...shown, right: ["harnesses.limits"] }
    const bar = {
      ...shown,
      right: ["terminal.ports", "git.branch", "harnesses.limits"],
    }
    // The branch the bar did not show stays, though what it stood after
    // is off it.
    expect(written(bar, shown, off).right).toEqual([
      "harnesses.limits",
      "git.branch",
    ])
    expect(written(off, off, shown)).toEqual(shown)
  })

  it("writes none of Banda's own a window showed though no list names it, unless moved to another part, so the old window puts back none the new took off (#3920)", () => {
    const bar = { left: [], center: [], right: ["clock.now"] }
    const shown = {
      left: [],
      center: [],
      right: ["clock.now", "window.update"],
    }
    // The clock moved before it: the update stays unnamed.
    expect(
      written(bar, shown, { ...shown, right: ["window.update", "clock.now"] })
        .right
    ).toEqual(["clock.now"])
    // Moved to the left, it is named there.
    expect(
      written(bar, shown, {
        left: ["window.update"],
        center: [],
        right: ["clock.now"],
      })
    ).toEqual({ left: ["window.update"], center: [], right: ["clock.now"] })
  })
})

describe("[bar]'s off, after a move in the new window", () => {
  const bar = (right: string[]) => ({ left: [], center: [], right })
  it("names Banda's own that no part holds, as the Person took them off, and no more once one is back (#3920)", () => {
    expect(
      offAfter([], bar(["clock.now", "window.problems", "window.connection"]))
    ).toEqual(["window.update"])
    expect(
      offAfter(
        ["window.update", "window.connection"],
        bar(["window.update", "window.problems", "window.connection"])
      )
    ).toEqual([])
    // An id it named that is no one of Banda's own stays as it was.
    expect(offAfter(["git.branch"], bar(["window.problems"]))).toEqual([
      "git.branch",
      "window.update",
      "window.connection",
    ])
  })
})

describe("the clock in the tray, after a move in the new window (#2742, row 57)", () => {
  const bar = (right: string[], left: string[] = []) => ({
    left,
    center: [],
    right,
  })
  const OWN = ["window.update", "window.problems", "window.connection"]
  // Banda's right lists the clock for the old window; the new one keeps
  // it in its tray, so it shows the rest.
  const listed = bar(["harnesses.limits", "clock.now", ...OWN])
  const shown = bar(["harnesses.limits", ...OWN])

  it("stays off until the Person puts it on a part", () => {
    expect(offAfter(["clock.now"], shown)).toEqual(["clock.now"])
    expect(offAfter(["clock.now"], bar(["clock.now", ...OWN]))).toEqual([])
  })

  it("is written where it stood for the old window while another moves", () => {
    expect(
      written(listed, shown, bar([...OWN, "harnesses.limits"])).right
    ).toEqual([...OWN, "harnesses.limits", "clock.now"])
  })

  it("stands where it was dropped, once, on the right or on another part", () => {
    const last = bar(["harnesses.limits", ...OWN, "clock.now"])
    expect(written(listed, shown, last).right).toEqual(last.right)
    const left = bar(["harnesses.limits", ...OWN], ["clock.now"])
    expect(written(listed, shown, left)).toEqual(left)
  })
})
