import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { within } from "./within"

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

const reasonOf = (signal: AbortSignal) => (signal.reason as Error).name

test("it ends in its time, as the browser's own would", () => {
  const ends = within(10)
  vi.advanceTimersByTime(9)
  expect(ends.aborted).toBe(false)
  vi.advanceTimersByTime(1)
  expect(reasonOf(ends)).toBe("TimeoutError")
})

test("it ends as what stops it does, for that reason, and leaves no timer", () => {
  const stop = new AbortController()
  const ends = within(10, stop.signal)
  expect(ends.aborted).toBe(false)
  stop.abort(new Error("enough"))
  expect(ends.reason).toBe(stop.signal.reason)
  expect(vi.getTimerCount()).toBe(0)

  const late = within(10, stop.signal)
  expect(late.reason).toBe(stop.signal.reason)
  expect(vi.getTimerCount()).toBe(0)
})

test("what may stop it is let go of once its time is up", () => {
  const stop = new AbortController()
  const added = vi.spyOn(stop.signal, "addEventListener")
  const removed = vi.spyOn(stop.signal, "removeEventListener")
  const ends = within(10, stop.signal)
  vi.advanceTimersByTime(10)
  expect(reasonOf(ends)).toBe("TimeoutError")
  expect(removed).toHaveBeenCalledWith("abort", added.mock.calls[0]![1])
})
