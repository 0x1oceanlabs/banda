import { expect, test } from "vitest"
import { copies, editing, keyCodeOf } from "./input"

const LETTERS = "abcdefghijklmnopqrstuvwxyz"

test("the Person's edit chord takes its command, as a macOS machine needs; another chord takes none (#2023)", () => {
  const down = (key: string, mods: number, code = `Key${key.toUpperCase()}`) =>
    editing({ what: "down", key, code, mods })
  expect(down("a", 2)).toBe("selectAll")
  expect(down("c", 2)).toBe("copy")
  expect(down("x", 2)).toBe("cut")
  expect(down("z", 2)).toBe("undo")
  expect(down("Z", 2 | 8)).toBe("redo")
  expect(editing({ what: "up", key: "a", code: "KeyA", mods: 2 })).toBe(
    undefined
  )
  for (const [key, mods] of [
    ["a", 2 | 1],
    ["a", 2 | 8],
    ["a", 4],
    ["v", 2],
    ["f", 2],
    ["z", 2 | 1],
  ] as const)
    expect(down(key, mods)).toBe(undefined)
  // By its place on a Cyrillic layout, by its letter on QWERTZ (#5734).
  expect(down("с", 2, "KeyC")).toBe("copy")
  expect(down("z", 2, "KeyY")).toBe("undo")
  expect(down("y", 2, "KeyZ")).toBe(undefined)
  // An Arabic layout has signs at the letters' places with Shift.
  expect(down("~", 2 | 8, "KeyZ")).toBe("redo")
})

test("a copy or a cut is told by its letter, or by its place where the layout has no Latin one (#5734)", () => {
  const down = (key: string, code: string, mods = 2) =>
    copies({ kind: "key", what: "down", key, code, mods, repeat: false })
  expect(down("c", "KeyC")).toBe(true)
  expect(down("X", "KeyX", 4)).toBe(true)
  expect(down("с", "KeyC")).toBe(true)
  expect(down("ч", "KeyX")).toBe(true)
  // Dvorak: C is at I's place, and J at C's.
  expect(down("c", "KeyI")).toBe(true)
  expect(down("j", "KeyC")).toBe(false)
  expect(down("c", "KeyC", 0)).toBe(false)
  // Alt or Shift makes another chord of it, and Tab at a letter's place is
  // Tab.
  expect(down("Ч", "KeyX", 2 | 8)).toBe(false)
  expect(down("ç", "KeyC", 2 | 1)).toBe(false)
  expect(down("Tab", "KeyX")).toBe(false)
  expect(down("Dead", "KeyC")).toBe(true)
})

test("a key's code for Windows is its letter's, or its place's where it types none", () => {
  const of = (key: string, code: string, mods = 0) =>
    keyCodeOf({ key, code, mods })
  for (const [at, letter] of [...LETTERS].entries())
    expect(of(letter, "KeyQ")).toBe(65 + at)
  expect(of("я", "KeyZ")).toBe(90)
  expect(of("m", "Semicolon")).toBe(77)
  expect(of("&", "Digit1")).toBe(49)
  expect(of(";", "Semicolon")).toBe(186)
  // A sign at a letter's place is of that place, as on a Hebrew layout.
  expect(of("/", "KeyQ")).toBe(81)
  expect(of("~", "KeyZ", 8)).toBe(90)
  expect(of("Enter", "Enter")).toBe(13)
})
