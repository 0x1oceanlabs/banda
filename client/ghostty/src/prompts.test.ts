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

test("the rows a prompt starts on are found before and after a row, the scrollback's too (ADR 0161, decision 7)", async () => {
  const core = await GhosttyTerminalCore.create(20, 5, 8, 16, THEME, () => {})
  // Each command: its prompt's row, marked as Banda's shell integration
  // marks it (OSC 133), and a row it printed.
  let text = ""
  for (let i = 0; i < 6; i++) {
    text += `\x1b]133;A\x07$ \x1b]133;B\x07cmd${i}\r\n`
    text += `\x1b]133;C\x07out${i}\r\n`
  }
  core.write(text)
  // Twelve rows and the last prompt's: the prompts are on even rows.
  expect(core.scrollbarState()?.total).toBe(13)
  expect(core.promptRow(5, -1)).toBe(4)
  expect(core.promptRow(4, -1)).toBe(2)
  expect(core.promptRow(0, -1)).toBeNull()
  expect(core.promptRow(4, 1)).toBe(6)
  expect(core.promptRow(10, 1)).toBeNull()
  core.dispose()
})

test("a shell that marks no prompt has none to go to", async () => {
  const core = await GhosttyTerminalCore.create(20, 5, 8, 16, THEME, () => {})
  core.write("$ ls\r\nfile\r\n".repeat(5))
  expect(core.promptRow(9, -1)).toBeNull()
  expect(core.promptRow(0, 1)).toBeNull()
  core.dispose()
})
