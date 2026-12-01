import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { expect, test } from "vitest"
import { MOST, above, inTheWay, numbersIn, versionAt } from "../src/version"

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
