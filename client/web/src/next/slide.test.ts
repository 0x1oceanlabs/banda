import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { GOES, newSlide, RESTS, STAYS } from "./slide"

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

test("a pointer that passes by the logo pulls nothing out; one that rests there does (row 24)", () => {
  const { slid, logo, left } = newSlide()
  logo()
  vi.advanceTimersByTime(RESTS - 1)
  left()
  vi.advanceTimersByTime(1000)
  expect(slid.get()).toBe("in")
  logo()
  vi.advanceTimersByTime(RESTS)
  expect(slid.get()).toBe("out")
})

test("the window's edge pulls it out at once, and it goes a moment after the pointer left", () => {
  const { slid, over, left } = newSlide()
  over()
  expect(slid.get()).toBe("out")
  left()
  vi.advanceTimersByTime(STAYS - 1)
  expect(slid.get()).toBe("out")
  vi.advanceTimersByTime(1)
  expect(slid.get()).toBe("going")
  vi.advanceTimersByTime(GOES)
  expect(slid.get()).toBe("in")
})

test("it stays out as the pointer goes from one to another, and comes back while it goes", () => {
  const { slid, over, logo, left } = newSlide()
  over()
  left()
  vi.advanceTimersByTime(STAYS - 1)
  logo()
  vi.advanceTimersByTime(1000)
  expect(slid.get()).toBe("out")
  left()
  vi.advanceTimersByTime(STAYS)
  expect(slid.get()).toBe("going")
  over()
  vi.advanceTimersByTime(1000)
  expect(slid.get()).toBe("out")
})
