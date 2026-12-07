import { readFileSync } from "node:fs"
import { join } from "node:path"
import { beforeAll, expect, test, vi } from "vitest"
import { GhosttyTerminalCore } from "./t3/core"

// The adapter fetches its WebAssembly by URL, as a page does; here, from
// the vendored files.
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

const rowsKept = async (cols: number, scrollback?: number) => {
  const core = await GhosttyTerminalCore.create(
    cols,
    5,
    8,
    16,
    THEME,
    () => {},
    scrollback
  )
  core.write(Array.from({ length: 60_000 }, (_, n) => `row ${n}`).join("\r\n"))
  const total = core.scrollbarState()?.total ?? 0
  core.dispose()
  return total
}

test("a screen keeps at least the rows terminal.toml asks for, narrow or wide, and not many times more", async () => {
  for (const cols of [20, 120, 240]) {
    for (const rows of [1_000, 10_000, 20_000]) {
      const kept = await rowsKept(cols, rows)
      expect(kept, `${rows} rows at ${cols} columns`).toBeGreaterThanOrEqual(
        rows
      )
      // Ghostty keeps whole pages, and a narrow screen is sized as 160.
      expect(kept, `${rows} rows at ${cols} columns`).toBeLessThan(
        rows * (160 / Math.min(cols, 160)) * 1.5 + 10_000
      )
    }
  }
  // None asked: 10,000, as T3's adapter meant.
  expect(await rowsKept(120)).toBeGreaterThanOrEqual(10_000)
}, 120_000)
