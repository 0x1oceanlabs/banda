import { expect, test } from "vitest"
import { contextWords, costWords, shareOf, usedWords } from "./usage"

test("how full the context is, and 0 where the Harness says no size", () => {
  const usage = { used: 128_000, size: 200_000 }
  expect(shareOf(usage)).toBe(64)
  expect(contextWords(usage)).toBe(
    "64% of the context used: 128K of 200K tokens"
  )
  expect(usedWords(usage)).toBe("64% · 128K of 200K")
  expect(shareOf({ used: 5, size: 0 })).toBe(0)
})

test("a cost reads as money, or as its number in what is no currency", () => {
  expect(costWords({ amount: 1.239, currency: "USD" })).toBe("$1.24")
  expect(costWords({ amount: 1.239, currency: "credits" })).toBe("1.24 credits")
  expect(costWords({ amount: 3, currency: "" })).toBe("3")
})
