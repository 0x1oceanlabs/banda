import { expect, test } from "vitest"
import { BROWSER_FILE } from "@banda/contract/browser"
import { saidBy, Spelling } from "./spelling"

/** A session as Chromium gives it: with the system's language to check. */
function fake() {
  const now = { languages: ["de"], enabled: true }
  /** Each language it had to check, which on Linux it fetches. */
  const had: string[] = []
  return {
    now,
    had,
    getSpellCheckerLanguages: () => now.languages,
    setSpellCheckerLanguages: (languages: string[]) => {
      now.languages = languages
      now.enabled = languages.length > 0
      had.push(...languages)
    },
    setSpellCheckerEnabled: (enabled: boolean) => {
      now.enabled = enabled
    },
  }
}

test("no session has a language to check until the file is known, nor while it says no", () => {
  const sessions = [fake(), fake()]
  const spelling = new Spelling(sessions)
  spelling.set(false)
  for (const { now, had } of sessions) {
    expect(now).toEqual({ languages: [], enabled: false })
    expect(had).toEqual([])
  }
})

test("turned on, each checks the system's language again, however often it was off", () => {
  const sessions = [fake(), fake()]
  const spelling = new Spelling(sessions)
  for (const on of [true, false, true]) spelling.set(on)
  for (const { now } of sessions)
    expect(now).toEqual({ languages: ["de"], enabled: true })
})

test("a browser.toml that does not read, whole or at its spelling, says nothing of it; wrong elsewhere, it does", () => {
  const file = (spelling: boolean | undefined) => ({
    [BROWSER_FILE.name]: { ...BROWSER_FILE.before, spelling },
  })
  const wrong = (name: string, key?: string) => [
    { path: `/home/ann/.config/banda/${name}`, message: "wrong", key },
  ]
  const read = (spelling: boolean | undefined, problems = wrong("look.toml")) =>
    saidBy({ files: file(spelling) as never, problems })
  expect(read(false)).toBe(false)
  expect(read(true)).toBe(true)
  // An older engine's.
  expect(read(undefined)).toBe(true)
  expect(read(true, wrong("browser.toml"))).toBeUndefined()
  expect(read(true, wrong("browser.toml", "spelling"))).toBeUndefined()
  expect(read(false, wrong("browser.toml", "home"))).toBe(false)
})
