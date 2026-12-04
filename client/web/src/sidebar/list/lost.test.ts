import { expect, test } from "vitest"
import { deleteWords, lostWords } from "./CardMenu"

test("what deleting a Task would lose of its Copy, in words", () => {
  expect(lostWords({ changed: 0, commits: 0 })).toBeUndefined()
  expect(lostWords({ changed: 1, commits: 0 })).toBe(
    "1 file changed, not committed"
  )
  expect(lostWords({ changed: 3, commits: 2 })).toBe(
    "3 files changed, not committed, and 2 commits that are nowhere else"
  )
  expect(lostWords({ changed: 0, commits: 1 })).toBe(
    "1 commit that is nowhere else"
  )
})

test("the delete dialog promises a Copy goes only once its host said nothing is lost", () => {
  expect(deleteWords(undefined, { state: "none" })).toBe(
    "Its messages go. This can't be undone."
  )
  expect(deleteWords("c1", { state: "nothing" })).toBe(
    "Its messages and its copy go. This can't be undone."
  )
  expect(deleteWords("c1", { state: "work", words: "1 file changed" })).toBe(
    "Its copy c1 has work that is nowhere else: 1 file changed."
  )
  expect(deleteWords("c1", { state: "asking" })).toContain("Looking at")
  expect(deleteWords("c1", { state: "unknown" })).toContain(
    "unless it has work that is nowhere else"
  )
})
