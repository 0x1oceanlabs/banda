import { expect, test } from "vitest"
import { isIssue, issueOf, issuePane } from "./IssuePane"

test("an issue's address is its page, whatever follows its number", () => {
  const page = "https://github.com/o/r/issues/7"
  expect(issueOf(page)).toBe(page)
  expect(issueOf(`${page}#issuecomment-1`)).toBe(page)
  expect(isIssue(new URL(page))).toBe(true)
})

test("an address that is no issue's is none", () => {
  expect(issueOf("#7")).toBeNull()
  expect(issueOf("https://github.com/o/r/pull/7")).toBeNull()
  expect(issueOf("https://example.com/o/r/issues/7")).toBeNull()
  expect(issueOf("https://github.com/o/r/issues/7x")).toBeNull()
  expect(isIssue(new URL("https://github.com/o/r/issues"))).toBe(false)
})

test("an issue has one Pane, named by its address or by its number as an Agent names it", () => {
  const { identity, title } = issuePane
  const byAddress = { issue: "https://github.com/o/r/issues/7" }
  expect(title(byAddress)).toBe("#7")
  expect(title({ issue: "7" })).toBe("#7")
  expect(identity?.(byAddress)).toBe(identity?.({ issue: "#7" }))
})
