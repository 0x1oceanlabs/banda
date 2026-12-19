import { expect, test } from "vitest"

import { boxed, EMPTY, sends, type Box, type Does } from "./box"

const after = (...did: Does[]) => did.reduce<Box>(boxed, EMPTY)

test("an empty box, or one of spaces, sends nothing", () => {
  expect(sends(EMPTY)).toBe(false)
  expect(sends(after({ does: "typed", text: "  \n " }))).toBe(false)
  expect(after({ does: "sent" })).toEqual(EMPTY)
  expect(sends(after({ does: "typed", text: "hello" }))).toBe(true)
})

test("what is sent leaves the box at once, and nothing else goes until it has its word", () => {
  const going = after({ does: "typed", text: " hello " }, { does: "sent" })
  expect(going).toEqual({ text: "", going: "hello" })
  const more = boxed(going, { does: "typed", text: "and more" })
  expect(sends(more)).toBe(false)
  expect(boxed(more, { does: "sent" })).toBe(more)
  expect(boxed(more, { does: "went", went: { sent: true } })).toEqual({
    text: "and more",
  })
})

test("what did not go is back in the box, before what was written since, with why", () => {
  const unsent = after(
    { does: "typed", text: "hello" },
    { does: "sent" },
    { does: "typed", text: "and more" },
    { does: "went", went: { unsent: "no link to devbox" } }
  )
  expect(unsent).toEqual({
    text: "hello\nand more",
    unsent: "no link to devbox",
  })
  // Sent again, the word of the one before goes with it.
  expect(boxed(unsent, { does: "sent" })).toEqual({
    text: "",
    going: "hello\nand more",
  })
})

test("a word of what went with nothing on its way changes nothing", () => {
  const box = after({ does: "typed", text: "hello" })
  expect(boxed(box, { does: "went", went: { unsent: "late" } })).toBe(box)
})

test("what the page would write goes under what is written, a quotation as one", () => {
  expect(after({ does: "writes", text: "a line" }).text).toBe("a line")
  expect(
    after(
      { does: "typed", text: "mine" },
      { does: "writes", text: "one\ntwo", quote: true }
    ).text
  ).toBe("mine\n> one\n> two\n\n")
})

test("why one did not go is said until the Person writes on", () => {
  let box = boxed({ text: "long" }, { does: "sent" })
  box = boxed(box, { does: "went", went: { unsent: "too long" } })
  expect(box).toEqual({ text: "long", unsent: "too long" })
  expect(boxed(box, { does: "typed", text: "lon" })).toEqual({
    text: "lon",
    going: undefined,
  })
})
