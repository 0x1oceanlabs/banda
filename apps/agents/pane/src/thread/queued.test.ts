import { expect, test } from "vitest"
import { whyWaits } from "./queued"

test("a waiting message says why it cannot go now, and only then", () => {
  expect(whyWaits("asks", "Claude")?.word).toBe("Waits for your answer")
  expect(whyWaits("stopping", "Claude")?.title).toBe(
    "Claude is stopping: it goes once it has stopped."
  )
  for (const now of ["starts", "joins", "takes_over", undefined] as const)
    expect(whyWaits(now, "Claude")).toBeUndefined()
})
