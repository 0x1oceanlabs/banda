import type { Pull, Snapshot } from "@banda/contract/pulls"
import { expect, test } from "vitest"
import { pullStateOf } from "./pulls"

test("a pull request stands as its checks do, until it lands; one not read yet, or with no checks, has no state (ADR 0076, decision 2)", () => {
  const state = (snapshot?: Partial<Snapshot>) =>
    pullStateOf({ snapshot } as Pull)
  expect(state({ checks: "passing" })).toBe("passed")
  expect(state({ checks: "failing" })).toBe("failed")
  expect(state({ checks: "running" })).toBe("running")
  expect(state({ state: "merged", checks: "failing" })).toBe("merged")
  expect(state({ state: "closed" })).toBe("closed")
  expect(state({ state: "open" })).toBeUndefined()
  expect(state()).toBeUndefined()
})
