import { expect, test } from "vitest"
import { arcOfferOf } from "./MakeArc"

test("a Task's menu offers to make it an Arc, an Arc's the way back; the main one's, one put away's, and with no main Arc, nothing (#2742, row 74)", () => {
  const offer = (arc?: { main?: true }, archived = false, main = true) =>
    arcOfferOf({ ...(archived && { archived }), ...(arc && { arc }) }, main)
  expect(offer()).toBe("make")
  expect(offer({})).toBe("back")
  expect(offer({ main: true })).toBeUndefined()
  expect(offer(undefined, true)).toBeUndefined()
  expect(offer({}, true)).toBeUndefined()
  expect(offer(undefined, false, false)).toBeUndefined()
})
