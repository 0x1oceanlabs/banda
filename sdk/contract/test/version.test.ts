import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { expect, test } from "vitest"
import {
  MOST,
  above,
  dayIn,
  dayOf,
  BY_HAND,
  inTheWay,
  isReleased,
  notesOf,
  notesSince,
  numberOf,
  numbersIn,
  saidOf,
  todayOf,
  versionAt,
  versionSaid,
} from "../src/version"

const now = { major: 0, from: 1 }

test("a release's N counts main's commits from where its major began", () => {
  expect(versionAt(1756, now)).toBe("0.1756.0")
  expect(versionAt(1, now)).toBe("0.1.0")
  // At a new major Roma sets `from` to about main's count, so N starts
  // again.
  expect(versionAt(9000, { major: 1, from: 9000 })).toBe("1.1.0")
  expect(versionAt(9122, { major: 1, from: 9000 })).toBe("1.123.0")
})

test("the build refuses an N below 1 or above what Windows keeps", () => {
  expect(() => versionAt(8999, { major: 1, from: 9000 })).toThrow("below 1")
  expect(versionAt(MOST, now)).toBe(`0.${MOST}.0`)
  expect(() => versionAt(MOST + 1, now)).toThrow("above 65000")
  expect(() => versionAt(1.5, now)).toThrow("no version")
})

test("release.toml holds the numbers the build counts with", () => {
  const file = resolve(import.meta.dirname, "../../../.github/release.toml")
  // Roma's numbers, whatever they are: the build reads them here.
  const { major, from } = numbersIn(readFileSync(file, "utf8"))
  expect([major, from].every(Number.isInteger)).toBe(true)
  expect(numbersIn("major = 1 # the launch\nfrom=9000\n")).toEqual({
    major: 1,
    from: 9000,
  })
  expect(() => numbersIn("major = 0\n")).toThrow("no from")
  expect(() => numbersIn('major = "0"\nfrom = 1\n')).toThrow("no major")
})

test("a plain version is above every Dev numbered by a run", () => {
  // The last Dev of the old numbers, and the first plain one.
  expect(above("0.1756.0", "0.1.0-dev.969")).toBe(true)
  expect(above("0.1.0-dev.969", "0.1756.0")).toBe(false)
  expect(above("0.1757.0", "0.1756.0")).toBe(true)
  expect(above("0.10000.0", "0.9999.0")).toBe(true)
  expect(above("1.1.0", "0.64999.0")).toBe(true)
  expect(above("0.1756.0", "0.1756.0")).toBe(false)
  // Nothing is above, or below, a version Banda does not publish.
  expect(above("0.1756.0", "0.0.0-local")).toBe(false)
  expect(above("0.0.0-local", "0.0.0")).toBe(false)
})

test("a version at or below one that is out is in its way", () => {
  const out = ["0.1.0-dev.969", "0.1756.0", "0.1760.0"]
  expect(inTheWay("0.1761.0", out)).toBeUndefined()
  expect(inTheWay("0.1759.0", out)).toBe("0.1760.0")
  expect(inTheWay("0.1760.0", out)).toBe("0.1760.0")
  expect(inTheWay("0.1761.0", ["nightly", "0.0.0-local"])).toBeUndefined()
  expect(inTheWay("0.1761.0", [])).toBeUndefined()
})

test("a Person reads a version's number and the day of its commit", () => {
  // ADR 0141, decision 1's table.
  const today = "2026-12-01"
  expect(saidOf("Banda", "0.1751.0", "2026-12-01", "2026-12-03")).toBe(
    "Banda 1751 · 1 Dec"
  )
  expect(saidOf("Banda Dev", "0.1763.0", today, today)).toBe(
    "Banda Dev 1763 · today"
  )
  expect(saidOf("Banda", "1.123.0", "2027-03-04", "2027-03-09")).toBe(
    "Banda 1.123 · 4 Mar"
  )
  expect(saidOf("Banda", "1.123.1", "2027-03-04", "2027-03-09")).toBe(
    "Banda 1.123.1 · 4 Mar"
  )
  // A day of another year says its year; a build told no date, none.
  expect(saidOf("Banda", "0.1751.0", "2026-12-01", "2027-01-02")).toBe(
    "Banda 1751 · 1 Dec 2026"
  )
  expect(saidOf("Banda Dev", "0.1763.0")).toBe("Banda Dev 1763")
  expect(saidOf("Banda Dev", "0.1763.0", "yesterday", today)).toBe(
    "Banda Dev 1763"
  )
  // With no reader's day, as a release's title: the day alone.
  expect(saidOf("Banda Dev", "0.1763.0", today)).toBe("Banda Dev 1763 · 1 Dec")
  // A checkout's build has no number a release names: its name alone.
  expect(saidOf("Banda Local", "0.0.0-local", today, today)).toBe("Banda Local")
  expect(saidOf("Banda Local", BY_HAND)).toBe("Banda Local")
  expect(isReleased("0.1763.0")).toBe(true)
  // A build by hand carries the workspace's version, as Cargo.toml has it.
  const cargo = readFileSync(
    resolve(import.meta.dirname, "../../../Cargo.toml"),
    "utf8"
  )
  expect(cargo).toContain(`\nversion = "${BY_HAND}"\n`)
})

test("a release's notes say its commit's day and a line for each PR", () => {
  // The text the engine's test reads (`feed::Notes::read`).
  expect(
    notesOf(
      "0.1763.0",
      "c0e3041f52167025",
      "2026-12-01",
      "feat(release): a Dev is numbered by main's count",
      [
        {
          number: 1984,
          title: "feat(release): a Dev is numbered by main's count",
        },
        {
          number: 1975,
          title: "feat(engine): banda --version says its commit and its date",
        },
      ]
    )
  ).toBe(
    "0.1763.0, built from c0e3041 on 2026-12-01: feat(release): a Dev is numbered by main's count\n\n- #1984 feat(release): a Dev is numbered by main's count\n- #1975 feat(engine): banda --version says its commit and its date"
  )
  expect(notesOf("0.1763.0", "c0e3041", "2026-12-01", "fix: a thing", [])).toBe(
    "0.1763.0, built from c0e3041 on 2026-12-01: fix: a thing"
  )
})

test("a Stable's notes keep the Dev's first line and name the PRs since the Stable before", () => {
  const dev =
    "0.1763.0, built from c0e3041 on 2026-12-01: fix: a thing on 2026-11-30: again\n\n- #1984 the last one"
  expect(dayIn(dev)).toBe("2026-12-01")
  expect(
    notesSince(dev, [
      { number: 1975, title: "an older one" },
      { number: 1984, title: "the last one" },
    ])
  ).toBe(
    "0.1763.0, built from c0e3041 on 2026-12-01: fix: a thing on 2026-11-30: again\n\n- #1975 an older one\n- #1984 the last one"
  )
  expect(notesSince(dev, [])).toBe(dev.split("\n")[0])
  // The notes of the releases from before they said the day.
  for (const old of [
    "0.1776.0, built from dad9196: feat(release): one function on 2026-12-01",
    "Built from 1fe6e7c: feat(workspaces): what an Agent opens",
    "0.1.0, built from c0e3041 on 2026-13-01: no day",
    "",
  ]) {
    expect(dayIn(old), old).toBeUndefined()
  }
})

test("a version's number leaves out what never changes", () => {
  expect(numberOf("0.1751.0")).toBe("1751")
  expect(numberOf("0.1751.2")).toBe("1751.2")
  expect(numberOf("1.123.0")).toBe("1.123")
  // A Dev from before the count, and what Banda does not publish.
  expect(numberOf("0.1.0-dev.969")).toBe("dev.969")
  expect(numberOf("0.0.0-local")).toBe("0.0.0-local")
  // What is no day says none; the reader's day is UTC's, as a build's.
  for (const odd of ["2026-13-01", "2026-12-00", "2026-02-31", "1 Dec"]) {
    expect(dayOf(odd), odd).toBeUndefined()
  }
  expect(todayOf(Date.UTC(2026, 11, 1, 23, 30))).toBe("2026-12-01")
  expect(dayOf("2026-12-01", todayOf(Date.UTC(2026, 11, 2, 0, 30)))).toBe(
    "1 Dec"
  )
})

test("a Person's number reads back to its version", () => {
  expect(versionSaid("1751", 0)).toBe("0.1751.0")
  expect(versionSaid(" 1751.2 ", 0)).toBe("0.1751.2")
  // Said whole, with its tag's `v`, or without its last `.0`.
  expect(versionSaid("0.1751.0", 0)).toBe("0.1751.0")
  expect(versionSaid("v0.1751.0", 0)).toBe("0.1751.0")
  expect(versionSaid("0.1751", 0)).toBe("0.1751.0")
  expect(versionSaid("0.1.0-dev.969", 0)).toBe("0.1.0-dev.969")
  // From the launch a Person says the major, and a number of the years
  // before it still reads to its own version.
  expect(versionSaid("1.123", 1)).toBe("1.123.0")
  expect(versionSaid("1.123.1", 1)).toBe("1.123.1")
  expect(versionSaid("0.1751", 1)).toBe("0.1751.0")
  expect(versionSaid("1751.2", 1)).toBe("0.1751.2")
  expect(versionSaid("123", 1)).toBeUndefined()
  for (const odd of ["", "dev.969", "01751", "1751.", "1.2.3.4", "newest"]) {
    expect(versionSaid(odd, 0), odd).toBeUndefined()
  }
  // What a Person reads is what they may say back.
  for (const [version, major] of [
    ["0.1751.0", 0],
    ["0.1751.2", 0],
    ["0.1751.2", 1],
    ["1.123.0", 1],
    ["1.123.1", 1],
  ] as const) {
    expect(versionSaid(numberOf(version), major)).toBe(version)
  }
})
