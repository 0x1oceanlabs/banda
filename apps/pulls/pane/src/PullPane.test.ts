import { expect, test } from "vitest"
import type { Page } from "@banda/contract/pulls"
import { codeOf, isPull, pageOf } from "./PullPane"

test("a pull request's address, or one of its tabs, is its page", () => {
  const page = "https://github.com/o/r/pull/7"
  expect(pageOf(page)).toBe(page)
  expect(pageOf(`${page}/files#diff-1`)).toBe(page)
  expect(pageOf(`${page}/checks?x=1`)).toBe(page)
  expect(isPull(new URL(`${page}/commits`))).toBe(true)
})

test("an address that is no pull request's is none", () => {
  expect(pageOf("#7")).toBeNull()
  expect(pageOf("https://github.com/o/r/issues/7")).toBeNull()
  expect(pageOf("https://example.com/o/r/pull/7")).toBeNull()
  expect(pageOf("https://github.com/o/r/pull/7x")).toBeNull()
})

test("its code is a compare of its base and head, which git's Diff opens", () => {
  const page = {
    pull: { host: "github.com", repo: "o/r", number: 7 },
    base_oid: "a1",
    head_oid: "b2",
  } as Page
  expect(codeOf(page)).toBe("https://github.com/o/r/compare/a1...b2")
  expect(codeOf({ ...page, base_oid: "" })).toBeNull()
})
