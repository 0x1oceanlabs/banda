import { readFileSync } from "node:fs"
import { expect, test } from "vitest"
import { onWeb, pressOf, ruleAt, siteAt } from "./hands"

/** The cases the engine's `site.rs` runs too. */
const cases = JSON.parse(
  readFileSync(new URL("../../cases/sites.json", import.meta.url), "utf8")
) as {
  sites: { url: string; host: string | null; site: string | null }[]
  rules: {
    set: Record<string, string>
    cases: { url: string; rule: string | null }[]
  }
}

test("a site is its page's domain as the engine takes it, and this computer's own pages none", () => {
  for (const { url, host, site } of cases.sites)
    expect(siteAt(url), url).toEqual(host === null ? null : { host, site })
})

test("a rule is the host's, or the nearest domain's above it up to the site", () => {
  const { set, cases: rules } = cases.rules
  for (const { url, rule } of rules)
    expect(ruleAt(set, siteAt(url)!) ?? null, url).toBe(rule)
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
