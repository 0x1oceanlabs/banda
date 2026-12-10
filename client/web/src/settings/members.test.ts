import type { Member } from "@banda/contract"
import type { PairedDevice } from "@banda/contract/network"
import { expect, test } from "vitest"
import { removeWords, shownMembers, trustWords, yourRole } from "./members"

const DEC_3 = Date.UTC(2026, 11, 3, 12)

const OWNER: Member = { person: "01a0-roma", role: "admin", owner: true }
const ANN: Member = {
  person: "01b0-ann",
  role: "admin",
  name: "Ann",
  invited_by: OWNER.person,
  since: DEC_3,
}
const MAX: Member = {
  person: "01c0-max",
  role: "member",
  name: "Max",
  invited_by: ANN.person,
  since: DEC_3,
}
const OLD: Member = { person: "01d0-old", role: "viewer" }

const device = (
  name: string,
  person?: string,
  removed = false
): PairedDevice => ({
  id: `id-${name}`,
  name,
  kind: "desktop",
  key: `key-${name}`,
  here: false,
  added_at: 1,
  ...(person !== undefined && { person }),
  ...(removed && { removed_at: 2 }),
})

test("each member is shown by their name, theirs marked, with their devices and who brought them, by that member's name (ADR 0179)", () => {
  const devices = [
    device("arc"),
    device("Roma's iPhone"),
    device("arcm", MAX.person),
    device("old phone", MAX.person, true),
  ]
  const shown = shownMembers([OWNER, ANN, { ...MAX, you: true }, OLD], devices)
  expect(shown.map(({ title, about }) => [title, about])).toEqual([
    ["Owner", "2 devices"],
    ["Ann", "no device here · invited by Owner, 3 Dec"],
    ["Max (you)", "1 device · invited by Ann, 3 Dec"],
    // A member from before names were said.
    ["Person 01d0-old", "no device here"],
  ])
})

test("the owner reads themselves as You; with no devices read, no count is said", () => {
  const shown = shownMembers([{ ...OWNER, you: true }, ANN])
  expect(shown.map(({ title, about }) => [title, about])).toEqual([
    ["You", undefined],
    ["Ann", "invited by You, 3 Dec"],
  ])
})

test("whose role the caller has is the engine's mark", () => {
  expect(yourRole([OWNER, { ...MAX, you: true }])).toBe("member")
  expect(yourRole([OWNER, MAX])).toBeUndefined()
})

test("Remove asks once, with what the member loses", () => {
  const [, ann, max] = shownMembers(
    [OWNER, ANN, MAX],
    [device("arcm", MAX.person)]
  )
  expect(removeWords(max!, "team")).toBe(
    "Remove Max? Their device loses team at once."
  )
  expect(removeWords(ann!, "team")).toBe("Remove Ann? They lose team at once.")
})

test("an invitation warns of what its Person can read where they run programs, and a viewer's does not", () => {
  expect(trustWords("member", "team")).toMatch(
    /^Members run programs as team's own user/
  )
  expect(trustWords("admin", "team")).toBeDefined()
  expect(trustWords("viewer", "team")).toBeUndefined()
})
