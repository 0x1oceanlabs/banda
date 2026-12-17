import { HOUR, MINUTE } from "@banda/ui/lib/words"
import { expect, test } from "vitest"
import { awakeNowWords, byHandChoices, byHandOf, byHandValue } from "./by-hand"

const at = (hour: number, day = 17) =>
  new Date(2026, 11, day, hour, 0).getTime()

test("awake-until is read as the engine reads it: until a time, until turned off, or off once its time is past", () => {
  const now = at(12)
  expect(byHandOf("turned-off", now)).toBe("turned-off")
  expect(byHandOf(new Date(at(18)).toISOString(), now)).toBe(at(18))
  for (const off of [
    "",
    undefined,
    42,
    "soon",
    new Date(now).toISOString(),
    // A time with no offset, or a day alone, the engine does not read.
    "2026-12-17T18:00:00",
    "2026-12-18",
  ])
    expect(byHandOf(off, now)).toBe("off")
})

test("what is picked is written as it is read, and off takes the line out", () => {
  const now = at(12)
  for (const { by } of byHandChoices("off", now))
    expect(byHandOf(byHandValue(by), now)).toBe(by)
  expect(byHandValue("off")).toBeNull()
})

test("it offers off, an hour, 18:00, tomorrow's once it is past, and until turned off", () => {
  expect(byHandChoices("off", at(12))).toEqual([
    { id: "off", words: "Off", by: "off" },
    { id: "hour", words: "1 hour", by: at(12) + HOUR },
    { id: "evening", words: "Until 18:00", by: at(18) },
    { id: "turned-off", words: "Until I turn it off", by: "turned-off" },
  ])
  expect(byHandChoices("off", at(18))[2]).toEqual({
    id: "evening",
    words: "Until tomorrow 18:00",
    by: at(18, 18),
  })
})

test("what stands is always one of them: a time of its own is one more", () => {
  const ids = (by: number | "turned-off", now: number) =>
    byHandChoices(by, now).filter((one) => one.by === by)
  expect(ids("turned-off", at(12)).map((one) => one.id)).toEqual(["turned-off"])
  expect(ids(at(18), at(12)).map((one) => one.id)).toEqual(["evening"])
  expect(ids(at(12) + 45 * MINUTE, at(12))).toEqual([
    { id: "until", words: "Until 12:45", by: at(12) + 45 * MINUTE },
  ])
})

test("the cup says why the machine is awake now: by hand first, with its Agents where they hold it too", () => {
  const now = at(12)
  expect(awakeNowWords("turned-off", "by-hand", 0, now)).toBe(
    "Awake now: you keep it until you turn it off."
  )
  expect(awakeNowWords(at(18), "working", 4, now)).toBe(
    "Awake now: you keep it until 18:00. 4 Agents work too."
  )
  expect(awakeNowWords("off", "working", 1, now)).toBe(
    "Awake now: 1 Agent works."
  )
  expect(awakeNowWords("off", "working", 0, now)).toBe(
    "Awake now: for 10 minutes after the last Turn."
  )
  expect(awakeNowWords("off", "plugged-in", 2, now)).toBe(
    "Awake now: plugged in."
  )
  expect(awakeNowWords("off", null, undefined, now)).toBe(
    "It sleeps by itself when idle."
  )
  expect(awakeNowWords("off", "working", undefined, now)).toBe(
    "Awake now: for its Agents."
  )
  // Its engine holds nothing for the hand, as on Windows.
  expect(awakeNowWords("turned-off", null, 0, now)).toBe(
    "It sleeps by itself when idle."
  )
  // Before its engine says, the hand stands.
  expect(awakeNowWords("turned-off", undefined, 0, now)).toBe(
    "Awake now: you keep it until you turn it off."
  )
})
