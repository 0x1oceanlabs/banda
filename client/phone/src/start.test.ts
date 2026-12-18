import { expect, test } from "vitest"

import { start } from "./start"
import { fakeNative } from "./testing"

test("a link that does not start is said in its words, and starts when asked again", () => {
  const native = fakeNative()
  const starts = native.start
  let refuses = true
  native.start = (origin) => {
    if (refuses) throw new Error("the device's seed could not be read (-25308)")
    return starts(origin)
  }

  expect(start(native)).toEqual({
    failed: "the device's seed could not be read (-25308)",
  })

  refuses = false
  const again = start(native)
  expect("link" in again && again.link.key).toBe(starts("any"))
})
