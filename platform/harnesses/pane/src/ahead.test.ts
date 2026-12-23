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
  const told = aheadTold(ending("ahead", Date.UTC(2026, 11, 13, 12)), NOW, "m0")
  expect(told).toMatchObject({
    key: "ahead::work",
    kind: "asking",
    title: "Claude Work's sign-in ends on December 13",
    silent: true,
    buttons: [
      { action: "settings.open", args: { link: "agents", machine: "m0" } },
    ],
  })
})

test("on its day it sounds, and says whether it has ended, and on which machine", () => {
  const today = aheadTold(ending("today", NOW + DAY / 2), NOW, "m1", "arc")
  expect(today.title).toBe("Claude Work's sign-in on arc ends today")
  expect(today.key).toBe("ahead:arc:work")
  expect(today.silent).toBeUndefined()
  // Its button opens that machine's Accounts, whatever Pane is in front
  // (#5288).
  expect(today.buttons).toMatchObject([
    { args: { link: "agents", machine: "m1" } },
  ])
  expect(aheadTold(ending("today", NOW - 1), NOW, "m0").title).toBe(
    "Claude Work's sign-in has ended"
  )
})
