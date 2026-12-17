import { expect, test } from "vitest"
import { awayWords } from "./arc-words"

const now = new Date(2026, 11, 17, 18, 0).getTime()

test("an Arc away says since when, and how many messages wait for it, if any", () => {
  const since = new Date(2026, 11, 17, 14, 2).getTime()
  expect(awayWords("devbox arc", since, 3, now)).toBe(
    "devbox arc away since 14:02 · 3 waiting"
  )
  expect(awayWords("devbox arc", since, 0, now)).toBe(
    "devbox arc away since 14:02"
  )
  // Never heard by this window, as one restored with its machine away.
  expect(awayWords("devbox arc", undefined, 1, now)).toBe(
    "devbox arc is away · 1 waiting"
  )
})
