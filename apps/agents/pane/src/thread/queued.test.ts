import { expect, test } from "vitest"
import { whyWaits } from "./queued"

test("a waiting message says why it cannot go now, and only then", () => {
  expect(whyWaits("asks", false, "Claude")?.word).toBe("Waits for your answer")
  expect(whyWaits("stopping", false, "Claude")?.title).toBe(
    "Claude is stopping: it goes once it has stopped."
  )
  expect(whyWaits("restarts", false, "Claude")?.word).toBe(
    "Sends after the restart"
  )
  for (const now of ["starts", "joins", "takes_over", undefined] as const)
    expect(whyWaits(now, false, "Claude")).toBeUndefined()
  // A held queue says why with Continue, not in each message.
  expect(whyWaits("stopping", true, "Claude")).toBeUndefined()
})
