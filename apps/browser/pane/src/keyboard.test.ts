import type { Input } from "@banda/contract/browser"
import { expect, test } from "vitest"
import { HELD, typed, writes } from "./keyboard"

const key = (name: string): Input[] =>
  (["down", "up"] as const).map((what) => ({
    kind: "key",
    what,
    key: name,
    code: name,
    mods: 0,
    repeat: false,
  }))
const text = (words: string): Input => ({ kind: "text", text: words })

test("what a phone's keyboard wrote in the field goes as text, and what it took back as Backspaces", () => {
  expect(typed(HELD, HELD)).toEqual([])
  expect(typed(HELD, `${HELD}a`)).toEqual([text("a")])
  expect(typed(`${HELD}a`, `${HELD}ab`)).toEqual([text("b")])
  // A Backspace in a field nothing was typed in still says so.
  expect(typed(HELD, HELD.slice(1))).toEqual(key("Backspace"))
  expect(typed(`${HELD}ab`, HELD)).toEqual([
    ...key("Backspace"),
    ...key("Backspace"),
  ])
  // A word the keyboard corrects is taken back and written again.
  expect(typed(`${HELD}teh`, `${HELD}the `)).toEqual([
    ...key("Backspace"),
    ...key("Backspace"),
    text("he "),
  ])
  // A character of two halves is one Backspace, and is never cut.
  expect(typed(`${HELD}😀`, HELD)).toEqual(key("Backspace"))
  expect(typed(`${HELD}😀`, `${HELD}😁`)).toEqual([
    ...key("Backspace"),
    text("😁"),
  ])
})

test("a line's end goes as Enter", () => {
  expect(typed(HELD, `${HELD}\n`)).toEqual(key("Enter"))
  expect(typed(HELD, `${HELD}a\nb`)).toEqual([
    text("a"),
    ...key("Enter"),
    text("b"),
  ])
})

test("a press that names no key, or composes, is the field's to write", () => {
  const press = { key: "a", keyCode: 65, isComposing: false }
  expect(writes(press)).toBe(false)
  expect(writes({ ...press, key: "Enter", keyCode: 13 })).toBe(false)
  expect(writes({ ...press, key: "Unidentified", keyCode: 229 })).toBe(true)
  expect(writes({ ...press, key: "Process" })).toBe(true)
  expect(writes({ ...press, isComposing: true })).toBe(true)
})
