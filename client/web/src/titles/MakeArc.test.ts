import type { PersonId } from "@banda/contract"
import { expect, test } from "vitest"
import { arcOfferOf } from "./MakeArc"

test("a Task's menu offers to make it an Arc, an Arc's the way back, whichever of the Person's it is; one put away's, or another member's, nothing (#2742, row 74; ADR 0227, decision 2)", () => {
  expect(arcOfferOf({})).toBe("make")
  expect(arcOfferOf({ arc: {} })).toBe("back")
  expect(arcOfferOf({ archived: true })).toBeUndefined()
  expect(arcOfferOf({ archived: true, arc: {} })).toBeUndefined()
  expect(arcOfferOf({ arc: { of: "ann" as PersonId } })).toBeUndefined()
})
