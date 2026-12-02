import type { JsonValue } from "@banda/contract"
import { BANDA } from "@banda/contract/look"
import { expect, test } from "vitest"
import {
  accentOf,
  ACCENTS,
  accentValue,
  CORNERS,
  cornersOf,
  pictured,
} from "./appearance-keys"

const mine = (value: JsonValue) => ({ value, from: { layer: "file" } })
const theirs = (value: JsonValue) => ({ value, from: { layer: "theme" } })

test("the corners are the theme's own while the file says no roundness, else the choice of its number, and none for another", () => {
  expect(CORNERS.map((corner) => [corner.words, corner.value])).toEqual([
    ["Square", 0],
    ["Softer", 0.6],
    ["Theme's", "theme"],
    ["Rounder", 1.2],
  ])
  expect(cornersOf(undefined)).toBe("theme")
  // A theme's own roundness is the theme's, whatever its number.
  expect(cornersOf(theirs(0))).toBe("theme")
  expect(cornersOf(mine(0))).toBe(0)
  expect(cornersOf(mine(0.6))).toBe(0.6)
  expect(cornersOf(mine(1.2))).toBe(1.2)
  expect(cornersOf(mine(1))).toBeUndefined()
  expect(cornersOf(mine(0.85))).toBeUndefined()
})

test("eight accents: the theme's own takes the key out, six are the palette's by name, and violet is the first account's colour in the scheme that shows", () => {
  expect(ACCENTS.map((accent) => accent.title)).toEqual([
    "Theme's",
    "Violet",
    "Magenta",
    "Red",
    "Orange",
    "Yellow",
    "Green",
    "Grey",
  ])
  const [own, violet, magenta, ...rest] = ACCENTS
  expect(accentValue(own!, false)).toBeUndefined()
  expect(accentValue(own!, true)).toBeUndefined()
  expect(accentValue(magenta!, false)).toBe("magenta")
  expect(accentValue(magenta!, true)).toBe("magenta")
  expect(accentValue(rest.at(-1)!, true)).toBe("muted")
  expect(accentValue(violet!, false)).toBe(BANDA.light["account-1"])
  expect(accentValue(violet!, true)).toBe(BANDA.dark["account-1"])
})

test("the accent in force is the theme's own while the file says none, the one the file's value is of, and none for another colour", () => {
  expect(accentOf(undefined)?.title).toBe("Theme's")
  expect(accentOf(theirs("magenta"))?.title).toBe("Theme's")
  expect(accentOf(mine("red"))?.title).toBe("Red")
  expect(accentOf(mine("muted"))?.title).toBe("Grey")
  // Violet, picked in either scheme.
  expect(accentOf(mine(BANDA.light["account-1"]))?.title).toBe("Violet")
  expect(accentOf(mine(BANDA.dark["account-1"]))?.title).toBe("Violet")
  expect(accentOf(mine("cyan"))).toBeUndefined()
})

test("a picture's corner is the theme's, as much smaller as the picture, and never past half of what it rounds", () => {
  expect(pictured(26, 12)).toBe(9)
  expect(pictured(20, 12)).toBe(7)
  expect(pictured(0, 12)).toBe(0)
  expect(pictured(9999, 4)).toBe(4)
})
