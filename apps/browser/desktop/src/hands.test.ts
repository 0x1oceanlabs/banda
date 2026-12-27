import { readFileSync } from "node:fs"
import { expect, test } from "vitest"
import { hostAt, onWeb, pressOf } from "./hands"

/** The cases the engine's `site.rs` runs too, which has the sites and
 * their rules. */
const { sites } = JSON.parse(
  readFileSync(new URL("../../cases/sites.json", import.meta.url), "utf8")
) as { sites: { url: string; host: string | null }[] }

test("a page's host is the engine's, and this computer's own pages have none", () => {
  for (const { url, host } of sites) expect(hostAt(url), url).toBe(host ?? "")
})

test("a page on the web is at an http or https address, or blank", () => {
  expect(onWeb("https://mail.example.com/inbox")).toBe(true)
  expect(onWeb("http://localhost:5173/")).toBe(true)
  expect(onWeb("about:blank")).toBe(true)
  for (const url of [
    "file:///home/person/notes.txt",
    "chrome-extension://abc/popup.html",
    "devtools://devtools/bundled/inspector.html",
    "data:text/html,hi",
    "",
  ])
    expect(onWeb(url), url).toBe(false)
})

test("a press is Electron's key for Playwright's names, and a modifier it has not is refused", () => {
  expect(pressOf("Shift++")).toEqual({
    down: { type: "keyDown", keyCode: "+", modifiers: ["shift"] },
    char: true,
  })
  expect(pressOf("+").down.modifiers).toEqual([])
  expect(pressOf("Control+ArrowDown")).toEqual({
    down: { type: "keyDown", keyCode: "Down", modifiers: ["control"] },
    char: false,
  })
  expect(pressOf("Enter").char).toBe(true)
  for (const combo of ["Ctrl+W", "Cmd+L", "a+"])
    expect(() => pressOf(combo)).toThrow("is not a modifier")
})
