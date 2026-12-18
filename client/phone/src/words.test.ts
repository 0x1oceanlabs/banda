import { expect, test } from "vitest"

import { invitation } from "./pairing"
import { notAsked } from "./words"

const KEY = "k".repeat(43)
const SECRET = "s".repeat(43)
const said = (text: string) => {
  const read = invitation(text)
  return typeof read === "object" ? undefined : notAsked(read)
}

test("a link that does not read is said to be cut short or mistyped, never one of the two alone (#4345)", () => {
  const unread = /cut short or mistyped/
  // Cut short on its way.
  expect(said(`https://relay.example/#${KEY}.${SECRET.slice(0, 20)}`)).toMatch(
    unread
  )
  // Whole, with a character no key has.
  expect(said(`https://relay.example/#${KEY.slice(1)}!.${SECRET}`)).toMatch(
    unread
  )
})

test("a text that is no door\x27s link is said to be no invitation\x27s link", () => {
  for (const text of ["hello", `#${KEY}.${SECRET}`, "https://relay.example/"])
    expect(said(text)).toBe("This is not an invitation\x27s link.")
  // A whole link that reads is asked, and nothing is said of it.
  expect(said(`https://relay.example/#${KEY}.${SECRET}`)).toBeUndefined()
})
