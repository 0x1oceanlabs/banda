import { expect, test } from "vitest"
import { isSha, numberOf, textRefs } from "./bare-refs"

const found = (text: string) => textRefs(text).map((one) => one.text)

test("a number and a SHA standing apart are found, with where each starts", () => {
  expect(textRefs("See #2135 and 4c69e82.")).toEqual([
    { start: 4, text: "#2135" },
    { start: 14, text: "4c69e82" },
  ])
  expect(found("(#12), #13: merged at a4c9c42e5")).toEqual([
    "#12",
    "#13",
    "a4c9c42e5",
  ])
})

test("both ends of a range of commits are found", () => {
  expect(found("compare 4c69e82..a4c9c42e5 and 4c69e82...a4c9c42e5")).toEqual([
    "4c69e82",
    "a4c9c42e5",
    "4c69e82",
    "a4c9c42e5",
  ])
})

test("a colour of digits alone reads as a number, and one with a letter as neither", () => {
  expect(found("#333 and #1a2b3c4 and #fff")).toEqual(["#333"])
})

test("what is part of a word, a path or an address is left alone", () => {
  expect(found("issue#12 a#12 &#123; ##12 #12a")).toEqual([])
  expect(found("src/4c69e82/a.ts 4c69e82.txt x-4c69e82 4c69e82-x")).toEqual([])
  expect(found("https://github.com/o/r/commit/4c69e82 id=4c69e82")).toEqual([])
})

test("a number alone, and a word of letters alone, is no SHA", () => {
  expect(found("1234567 defaced deadbeef 20261208")).toEqual([])
  expect(isSha("4c69e82")).toBe(true)
  expect(isSha("4C69E82")).toBe(false)
  expect(isSha("4c69e8")).toBe(false)
})

test("a number is read from its word", () => {
  expect(numberOf("#42")).toBe(42)
  expect(numberOf("42")).toBeNull()
  expect(numberOf("#4c")).toBeNull()
})
