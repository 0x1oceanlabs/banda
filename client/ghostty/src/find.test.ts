import { readFileSync } from "node:fs"
import { join } from "node:path"
import { beforeAll, expect, it, vi } from "vitest"
import { cellsOf, findIn } from "./find"
import { GhosttyTerminalCore } from "./t3/core"

beforeAll(() => {
  vi.stubGlobal("fetch", async (url: string) => {
    const name = String(url).split("/").pop()!.split("?")[0]!
    return new Response(
      readFileSync(join(import.meta.dirname, "t3/vendor", name))
    )
  })
})

const THEME = {
  foreground: { r: 220, g: 221, b: 222 },
  background: { r: 10, g: 11, b: 12 },
  cursor: { r: 255, g: 255, b: 255 },
}

it("finds words in any case, a row each, at their offsets in the row", () => {
  const text = "make build\n\nok: Build done\nİstanbul BUILD"
  expect(findIn(text, { x: 0, y: 5 }, "build")).toEqual([
    { y: 5, from: 0, at: 5, length: 5 },
    { y: 7, from: 0, at: 4, length: 5 },
    { y: 8, from: 0, at: 9, length: 5 },
  ])
  // Its first row may start past the first column; words over a line
  // break are on no row.
  expect(findIn("ab\ncd", { x: 3, y: 0 }, "b")).toEqual([
    { y: 0, from: 3, at: 1, length: 1 },
  ])
  expect(findIn("ab\ncd", { x: 0, y: 0 }, "b\nc")).toEqual([])
  // Not by the locale: FILE is file anywhere.
  expect(findIn("a file", { x: 0, y: 0 }, "FILE")).toEqual([
    { y: 0, from: 0, at: 2, length: 4 },
  ])
  expect(findIn(text, { x: 0, y: 0 }, "")).toEqual([])
})

it("reads the whole screen, the scrollback too, a line a row", async () => {
  const core = await GhosttyTerminalCore.create(20, 4, 8, 16, THEME, () => {})
  try {
    const lines = Array.from({ length: 12 }, (_, n) => `line ${n}`)
    core.write(lines.join("\r\n") + "\r\n" + "x".repeat(25))
    const screen = core.screenText()!
    const found = findIn(screen.text, screen.start, "line 3")
    expect(found).toEqual([
      { y: screen.start.y + 3, from: 0, at: 0, length: 6 },
    ])
    // A line longer than a row wraps: each row is a line of its own.
    expect(screen.text.split("\n").slice(-2)).toEqual(["x".repeat(20), "xxxxx"])
    // The Person's selection stays as it was: none.
    expect(core.selectionText()).toBe("")
  } finally {
    core.dispose()
  }
})

it("takes the cells Ghostty drew a place in: after wide letters, emoji and marks", async () => {
  const core = await GhosttyTerminalCore.create(30, 3, 8, 16, THEME, () => {})
  try {
    core.write("漢字 ✅ e\u0301 build here")
    const screen = core.screenText()!
    const [found] = findIn(screen.text, screen.start, "build")
    const row = core.screenPointToViewport(0, found!.y)!.y
    // 漢 字 take 2 cells each, ✅ 2, é 1: build starts at cell 10.
    expect(cellsOf(core.snapshot().grid, row, found!)).toEqual({
      first: 10,
      last: 14,
    })
    const [wide] = findIn(screen.text, screen.start, "字")
    expect(cellsOf(core.snapshot().grid, row, wide!)).toEqual({
      first: 2,
      last: 3,
    })
  } finally {
    core.dispose()
  }
})
