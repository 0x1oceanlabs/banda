import { expect, test } from "vitest"
import { declaresOf, fromOf, tellsOf } from "./Settings"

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

test("an App's row says the first two things it tells Agents, and how many more", () => {
  const [put, bought] = ["Someone put an item on the list.", "One was bought."]
  expect(tellsOf([])).toBeUndefined()
  expect(tellsOf([put])).toBe(`Agents can hear: ${put}`)
  expect(tellsOf([put, bought])).toBe(`Agents can hear: ${put} ${bought}`)
  expect(tellsOf([put, bought, "Taken off.", "Emptied."])).toBe(
    `Agents can hear: ${put} ${bought} And 2 more.`
  )
})
