import { expect, test } from "vitest"
import { filesWords } from "./Messages"

test("the line of a Copy's files says what a rewind would do to them", () => {
  expect(filesWords(undefined)).toBe("Looking at its copy…")
  expect(filesWords({ files: 4 })).toBe(
    "Its copy goes back to how it was before this message: 4 files changed since."
  )
  expect(filesWords({ files: 1 })).toContain("1 file changed since.")
  expect(filesWords({ files: 0 })).toBe(
    "Its copy is as it was before this message."
  )
  expect(filesWords({ files: null })).toContain("kept no picture")
  expect(filesWords({ problem: "This machine is away." })).toBe(
    "This machine is away."
  )
})
