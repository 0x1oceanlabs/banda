import { HOUR } from "@banda/ui/lib/words"
import { expect, test } from "vitest"
import { byHandChoices, byHandOf, byHandValue, byHandWords } from "./by-hand"

const at = (hour: number, day = 17) =>
  new Date(2026, 11, day, hour, 0).getTime()

test("awake-until is read as the engine reads it: until a time, until turned off, or off once its time is past", () => {
  const now = at(12)
  expect(byHandOf("turned-off", now)).toBe("turned-off")
  expect(byHandOf(new Date(at(18)).toISOString(), now)).toBe(at(18))
  for (const off of ["", undefined, 42, "soon", new Date(now).toISOString()])
    expect(byHandOf(off, now)).toBe("off")
})

test("what is picked is written as it is read, and off takes the line out", () => {
  const now = at(12)
  for (const { by } of byHandChoices(now))
    expect(byHandOf(byHandValue(by), now)).toBe(by)
  expect(byHandValue("off")).toBeNull()
})

test("it offers an hour, 18:00, tomorrow's once it is past, and until turned off", () => {
  expect(byHandChoices(at(12))).toEqual([
    { words: "1 hour", by: at(12) + HOUR },
    { words: "Until 18:00", by: at(18) },
    { words: "Until I turn it off", by: "turned-off" },
  ])
  expect(byHandChoices(at(18))[1]).toEqual({
    words: "Until tomorrow 18:00",
    by: at(18, 18),
  })
})

test("it says until when", () => {
  expect(byHandWords("off", at(12))).toBe("Off")
  expect(byHandWords("turned-off", at(12))).toBe("Until I turn it off")
  expect(byHandWords(at(18), at(12))).toBe("Until 18:00")
})
