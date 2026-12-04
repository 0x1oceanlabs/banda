import { expect, test } from "vitest"
import { declaresOf, fromOf } from "./Settings"

test("an App says where it came from: its repository without the scheme, or its folder", () => {
  const git = { address: "https://github.com/owner/name", commit: "4c1e9a2" }
  expect(fromOf({ from: ".", git })).toBe("github.com/owner/name")
  expect(fromOf({ from: "hub", git })).toBe("github.com/owner/name/hub")
  expect(fromOf({ from: "/home/ada/deals" })).toBe("/home/ada/deals")
})

test("an App says what it shows, runs and keeps before it is installed", () => {
  expect(
    declaresOf({ site: true, code: false, data: false }, "this machine")
  ).toEqual([
    "A site, shown in a Pane.",
    "It runs no code on this machine.",
    "It keeps no data.",
  ])
  expect(declaresOf({ site: false, code: true, data: true }, "arc")).toEqual([
    "It runs code on arc, and gives your Agents tools.",
    "It keeps data in each Project.",
  ])
})
