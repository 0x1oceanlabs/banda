import { expect, test } from "vitest"
import { eyeFacts, lineOf, silentWords, type Watched } from "./eye"

const NOW = new Date(2026, 11, 27, 10, 15).getTime()
const at = (hour: number, minute: number, day = 27) =>
  new Date(2026, 11, day, hour, minute).getTime()
const wait = (more: Partial<Watched>): Watched => ({
  source: "agents.call",
  subject: "prices.now",
  label: "prices.now, every hour",
  since: at(7, 0),
  ...more,
})

test("a call says how often, through which App, its last look and its last change", () => {
  const on = wait({
    app: "prices",
    every: 3_600_000,
    next: at(11, 13),
    looked: at(10, 13),
    changed: at(12, 40, 24),
  })
  expect(eyeFacts(on, NOW)).toEqual([
    ["Looks", "every hour, through prices"],
    ["Last look", "2m ago"],
    ["Last change", "Dec 24, 12:40"],
  ])
  expect(silentWords(on, NOW)).toBeUndefined()
})

test("a call that gives no answer says since when in its line, and no last look", () => {
  const on = wait({
    app: "prices",
    every: 600_000,
    looked: at(7, 10),
    silent_since: at(7, 10),
  })
  expect(eyeFacts(on, NOW)).toEqual([
    ["Looks", "every 10 minutes, through prices"],
  ])
  expect(silentWords(on, NOW)).toBe("no answer since 7:10")
})

test("a time says when it comes next, and how often after", () => {
  const time = { source: "agents.time", app: undefined }
  expect(eyeFacts(wait({ ...time, next: at(18, 30) }), NOW)).toEqual([
    ["Next", "18:30"],
  ])
  const daily = wait({ ...time, next: at(9, 0, 28), every: 86_400_000 })
  expect(eyeFacts(daily, NOW)).toEqual([
    ["Next", "Dec 28, 9:00"],
    ["Then", "every day"],
  ])
})

test("another wait has no facts, so its line opens nothing", () => {
  expect(eyeFacts(wait({ source: "pulls" }), NOW)).toEqual([])
  expect(eyeFacts(wait({ source: "agents.tasks" }), NOW)).toEqual([])
})

test("a call's line is what its Agent meant, or its App; another's its label", () => {
  const call = wait({ app: "prices" })
  expect(lineOf({ ...call, words: "Tell you of the price" })).toEqual([
    "Tell you of the price",
  ])
  expect(lineOf(call)).toEqual(["prices"])
  const pull = wait({ source: "pulls", label: "#7", words: "Merge it" })
  expect(lineOf(pull)).toEqual(["#7", "Merge it"])
})

test("a period is said by the largest unit it is whole in, and an old look by its day", () => {
  const on = wait({ app: "prices", every: 90_000, looked: at(9, 30, 12) })
  expect(eyeFacts(on, NOW)).toEqual([
    ["Looks", "every 90 seconds, through prices"],
    ["Last look", "Dec 12, 9:30"],
  ])
})
