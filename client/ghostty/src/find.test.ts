import { readFileSync } from "node:fs"
import { join } from "node:path"
import { beforeAll, expect, it, vi } from "vitest"
import { findIn } from "./find"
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

it("finds words in any case, a row each, after wide letters in their cell", () => {
  const text = "make build\n\nok: Build done\n漢字 build"
  expect(findIn(text, { x: 0, y: 5 }, "BUILD")).toEqual([
    { x: 5, y: 5, cells: 5 },
    { x: 4, y: 7, cells: 5 },
    { x: 5, y: 8, cells: 5 },
  ])
  expect(findIn(text, { x: 0, y: 0 }, "")).toEqual([])
  // Its first row may start past the first column.
  expect(findIn("ab", { x: 3, y: 0 }, "b")).toEqual([{ x: 4, y: 0, cells: 1 }])
})

it("reads the whole screen, the scrollback too, a line a row", async () => {
  const core = await GhosttyTerminalCore.create(20, 4, 8, 16, THEME, () => {})
  try {
    const lines = Array.from({ length: 12 }, (_, n) => `line ${n}`)
    core.write(lines.join("\r\n") + "\r\n" + "x".repeat(25))
    const screen = core.screenText()!
    const found = findIn(screen.text, screen.start, "line 3")
    expect(found).toEqual([{ x: 0, y: screen.start.y + 3, cells: 6 }])
    // A line longer than a row wraps: each row is a line of its own.
    expect(screen.text.split("\n").slice(-2)).toEqual(["x".repeat(20), "xxxxx"])
    // The Person's selection stays as it was: none.
    expect(core.selectionText()).toBe("")
    core.revealScreenRow(found[0]!.y)
    const bar = core.scrollbarState()!
    expect(found[0]!.y).toBeGreaterThanOrEqual(bar.offset)
    expect(found[0]!.y).toBeLessThan(bar.offset + bar.len)
  } finally {
    core.dispose()
  }
})
