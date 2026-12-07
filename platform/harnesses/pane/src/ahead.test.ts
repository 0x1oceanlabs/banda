import { expect, test } from "vitest"
import type { Ending } from "@banda/contract/harnesses"
import { aheadTold } from "./ahead"

const DAY = 24 * 60 * 60 * 1000
const NOW = Date.UTC(2026, 11, 8, 12)
const ending = (word: Ending["word"], ends: number): Ending => ({
  account: "work",
  name: "Claude Work",
  ends,
  word,
})

test("five days ahead it says the day, quietly, and opens the Accounts", () => {
  const told = aheadTold(ending("ahead", Date.UTC(2026, 11, 13, 12)), NOW)
  expect(told).toMatchObject({
    key: "ahead::work",
    kind: "asking",
    title: "Claude Work's sign-in ends on December 13",
    silent: true,
    buttons: [{ action: "settings.open", args: { link: "agents" } }],
  })
})

test("on its day it sounds, and says whether it has ended, and on which machine", () => {
  const today = aheadTold(ending("today", NOW + DAY / 2), NOW, "arc")
  expect(today.title).toBe("Claude Work's sign-in on arc ends today")
  expect(today.key).toBe("ahead:arc:work")
  expect(today.silent).toBeUndefined()
  expect(aheadTold(ending("today", NOW - 1), NOW).title).toBe(
    "Claude Work's sign-in has ended"
  )
})
