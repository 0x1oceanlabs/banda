import { describe, expect, test } from "vitest"
import { actsHere, over } from "./looking"

describe("actsHere", () => {
  test("a click or a plain key is the Person working in the Thread", () => {
    expect(actsHere({ type: "pointerdown" })).toBe(true)
    expect(actsHere({ type: "keydown", key: "a" })).toBe(true)
    expect(actsHere({ type: "keydown", key: "Enter", shiftKey: true })).toBe(
      true
    )
  })

  test("a key with the mod is the window's, moving on", () => {
    expect(actsHere({ type: "keydown", key: "ArrowRight", altKey: true })).toBe(
      false
    )
    expect(actsHere({ type: "keydown", key: "c", ctrlKey: true })).toBe(false)
    expect(actsHere({ type: "keydown", key: "k", metaKey: true })).toBe(false)
  })

  test("a wheel is no act: the Strip scrolls by with it", () => {
    expect(actsHere({ type: "wheel" })).toBe(false)
  })
})

describe("over", () => {
  const at = { focused: true, what: 2 }

  test("a Thread whose work ends is new to look at, though it is open", () => {
    expect(over({ ...at, what: null }, at)).toBe(true)
  })

  test("so is one whose turn began and ended between two looks at it", () => {
    expect(over({ ...at, what: 1 }, at)).toBe(true)
    expect(over({ ...at, what: 0 }, { ...at, what: 1 })).toBe(true)
  })

  test("the focus gone, the look is over", () => {
    expect(over(at, { ...at, focused: false })).toBe(true)
  })

  test("the focus that follows a click keeps it", () => {
    expect(over({ ...at, focused: false }, at)).toBe(false)
  })

  test("a Thread only now read ended nothing, nor one that starts work", () => {
    expect(over({ focused: true }, at)).toBe(false)
    expect(over(at, { ...at, what: null })).toBe(false)
    expect(over(at, at)).toBe(false)
  })

  test("a rewind to an earlier turn ended nothing", () => {
    expect(over(at, { ...at, what: 1 })).toBe(false)
  })
})
