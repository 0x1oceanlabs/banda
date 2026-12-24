import type { Offer } from "@banda/contract/agents"
import { expect, test } from "vitest"
import {
  knownOf,
  matching,
  ownCommand,
  ownWord,
  sideWords,
  suggested,
} from "./slash"

const OFFER: Offer = {
  options: [],
  plans: true,
  slash_commands: [
    {
      name: "review",
      description: "Review the changes so far",
      hint: "what to look at",
    },
    { name: "compact", description: "Make room in the context" },
    { name: "plan", description: "The Harness's own plan" },
  ],
  skills: [],
  no_images: false,
}

const names = (commands: { name: string }[]) => commands.map((c) => c.name)

test("the window's own come first, and only where the Harness can plan", () => {
  expect(names(suggested(OFFER))).toEqual([
    "plan",
    "default",
    "review",
    "compact",
  ])
  expect(suggested(OFFER)[0].planMode).toBe(true)
  expect(names(suggested({ ...OFFER, plans: false }))).toEqual([
    "review",
    "compact",
    "plan",
  ])
})

test("a whole message of the window's own switches plan mode", () => {
  const all = suggested(OFFER)
  expect(ownCommand(" /plan ", all)).toBe(true)
  expect(ownCommand("/default", all)).toBe(false)
  expect(ownCommand("/plan the work", all)).toBeUndefined()
  expect(ownCommand("/review", all)).toBeUndefined()
  // Where the Harness cannot plan, `/plan` is the Harness's to run.
  expect(ownCommand("/plan", suggested({ ...OFFER, plans: false }))).toBe(
    undefined
  )
})

test("/side asks the side chat the words after it, only where one opens", () => {
  const all = suggested(OFFER, true)
  expect(names(all).slice(0, 3)).toEqual(["plan", "default", "side"])
  expect(sideWords("/side", all)).toBe("")
  expect(sideWords(" /side why\ntwo? ", all)).toBe("why\ntwo?")
  expect(sideWords("/sides", all)).toBeUndefined()
  expect(sideWords("see /side", all)).toBeUndefined()
  expect(sideWords("/side why", suggested(OFFER))).toBeUndefined()
  // No chip of a message's: it is never sent into the Task.
  expect(knownOf(all, []).commands?.has("side")).toBe(false)
})

test("names that fit best come first, then descriptions", () => {
  const all = suggested(OFFER)
  expect(names(matching(all, ""))).toEqual(names(all))
  expect(names(matching(all, "co"))).toEqual(["compact"])
  // `/plan` holds it only in its description: "before".
  expect(names(matching(all, "re"))).toEqual(["review", "plan"])
  expect(names(matching(all, "fault"))).toEqual(["default"])
  expect(names(matching(all, "CONTEXT"))).toEqual(["compact"])
  expect(names(matching(all, "zzz"))).toEqual([])
})

test("Banda's /clear is a command of every Task, and a slip shows only once its Harness says its own", () => {
  const clear = { name: "clear", description: "Forget what was said" }
  expect(knownOf([clear], []).commands).toBeUndefined()
  const said = [clear, { name: "review", description: "Review" }]
  expect(knownOf(said, []).commands).toEqual(new Set(["clear", "review"]))
})

test("one of the window's own commands is known by its words alone, before the Thread says what it offers (#5363)", () => {
  expect(ownWord(" /plan ")).toBe("/plan")
  expect(ownWord("/default")).toBe("/default")
  expect(ownWord("/side why\ntwo?")).toBe("/side")
  expect(ownWord("/plan the work")).toBeUndefined()
  expect(ownWord("/review")).toBeUndefined()
  expect(ownWord("see /side")).toBeUndefined()
})
