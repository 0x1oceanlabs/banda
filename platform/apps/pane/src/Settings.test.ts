import { expect, test } from "vitest"
import { fromOf } from "./Settings"

test("an App says where it came from: its repository without the scheme, or its folder", () => {
  const git = { address: "https://github.com/owner/name", commit: "4c1e9a2" }
  expect(fromOf({ from: ".", git })).toBe("github.com/owner/name")
  expect(fromOf({ from: "hub", git })).toBe("github.com/owner/name/hub")
  expect(fromOf({ from: "/home/ada/deals" })).toBe("/home/ada/deals")
})
