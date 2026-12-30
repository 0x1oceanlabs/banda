import { expect, test } from "vitest"
import { onWeb, pressOf } from "./hands"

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
