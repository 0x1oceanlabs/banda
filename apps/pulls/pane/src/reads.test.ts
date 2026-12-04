import type { Engine, ProjectId } from "@banda/contract"
import type { Page } from "@banda/contract/pulls"
import { afterEach, expect, test, vi } from "vitest"
import { forgetPulls, keptPull, readPull } from "./reads"

const R1 = "r1" as ProjectId
const PR = "https://github.com/o/r/pull/7"

/** An engine that counts its reads, each answered as `answer` says. */
function engine(answer: () => Promise<unknown>) {
  const call = vi.fn(answer)
  return { call, engine: { call } as unknown as Engine }
}

afterEach(() => {
  forgetPulls()
  vi.useRealTimers()
})

test("a read is kept a minute, and the Pane's own read is always new", async () => {
  vi.useFakeTimers()
  const page = { url: PR } as Page
  const { call, engine: on } = engine(() => Promise.resolve(page))
  expect(keptPull(R1, PR)).toBeUndefined()
  await readPull(on, R1, PR)
  await readPull(on, R1, PR)
  expect(call).toHaveBeenCalledTimes(1)
  expect(keptPull(R1, PR)).toBe(page)
  // The Pane asks with nothing kept as fresh, and leaves what it read.
  await readPull(on, R1, PR, 0)
  expect(call).toHaveBeenCalledTimes(2)
  vi.advanceTimersByTime(61_000)
  expect(keptPull(R1, PR)).toBeUndefined()
  await readPull(on, R1, PR)
  expect(call).toHaveBeenCalledTimes(3)
})

test("a read that failed is not kept", async () => {
  const { call, engine: on } = engine(() => Promise.reject(new Error("no")))
  await expect(readPull(on, R1, PR)).rejects.toThrow("no")
  await expect(readPull(on, R1, PR)).rejects.toThrow("no")
  expect(call).toHaveBeenCalledTimes(2)
})
