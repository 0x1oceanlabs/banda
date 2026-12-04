import { expect, test } from "vitest"
import { isPull, pageOf } from "./PullPane"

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
