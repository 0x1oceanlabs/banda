import { expect, test } from "vitest"
import { drawerOf, withClaim, withoutClaim } from "./claims"
import type { Asked } from "./state"

const question = (id: string, app?: string) =>
  ({
    id,
    turn: "u",
    at: 0,
    body: {
      kind: "question",
      title: "Let this Task use github.com in its browser on arc?",
      choices: [],
      state: "open",
      ...(app && { app }),
    },
  }) as unknown as Asked

test("an App's Question a filler claimed has no drawer, until the claim is let go", () => {
  const site = question("q1", "browser")
  expect(drawerOf(site, [])).toBe(site)
  const claimed = withClaim([], "q1")
  expect(drawerOf(site, claimed)).toBeUndefined()
  // Another Question of the Task's is drawn as ever.
  const other = question("q2", "browser")
  expect(drawerOf(other, claimed)).toBe(other)
  expect(drawerOf(site, withoutClaim(claimed, "q1"))).toBe(site)
  expect(drawerOf(undefined, claimed)).toBeUndefined()
})

test("a Harness's Question is never an App's to draw, whatever is claimed", () => {
  const harness = question("q1")
  expect(drawerOf(harness, withClaim([], "q1"))).toBe(harness)
})

test("a Question claimed twice stays claimed until both let it go", () => {
  const site = question("q1", "browser")
  const twice = withClaim(withClaim([], "q1"), "q1")
  const once = withoutClaim(twice, "q1")
  expect(drawerOf(site, once)).toBeUndefined()
  const none = withoutClaim(once, "q1")
  expect(drawerOf(site, none)).toBe(site)
  // Letting go what is not claimed changes nothing.
  expect(withoutClaim(none, "q1")).toBe(none)
})
