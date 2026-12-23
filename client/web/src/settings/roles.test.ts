import type { Member } from "@banda/contract"
import type { PairedDevice } from "@banda/contract/network"
import { expect, test } from "vitest"
import {
  removeWords,
  roleAbout,
  shownMembers,
  trustWords,
  unnamedOwner,
  youMay,
  yourRole,
} from "./roles"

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
    // Each by its Person, the owner's too, as `network.list` says them.
    device("arc", OWNER.person),
    device("Roma's iPhone", OWNER.person),
    device("arcm", MAX.person),
    device("old phone", MAX.person, true),
  ]
  const shown = shownMembers(
    [OWNER, ANN, { ...MAX, you: true }, OLD],
    "team",
    devices
  )
  expect(shown.map(({ title, about }) => [title, about])).toEqual([
    // The owner who has named no one, by the machine's name, not a role.
    ["team's Person", "2 devices"],
    ["Ann", "no device here · invited by team's Person, Dec 3"],
    ["Max (you)", "1 device · invited by Ann, Dec 3"],
    // A member from before names were said.
    ["Person 01d0-old", "no device here"],
  ])
})

test("the owner reads themselves as You, named or not; with no devices read, no count is said", () => {
  for (const owner of [OWNER, { ...OWNER, name: "Roma" }]) {
    const shown = shownMembers([{ ...owner, you: true }, ANN], "team")
    expect(shown.map(({ title, about }) => [title, about])).toEqual([
      ["You", undefined],
      ["Ann", "invited by You, Dec 3"],
    ])
  }
})

test("the owner who named themselves is read by that name (ADR 0179, decision 23)", () => {
  const shown = shownMembers(
    [
      { ...OWNER, name: "Roma" },
      { ...ANN, you: true },
    ],
    "team"
  )
  expect(shown.map(({ title, about }) => [title, about])).toEqual([
    ["Roma", undefined],
    ["Ann (you)", "invited by Roma, Dec 3"],
  ])
})

test("whose role the caller has is the engine's mark", () => {
  expect(yourRole([OWNER, { ...MAX, you: true }])).toBe("member")
  expect(yourRole([OWNER, MAX])).toBeUndefined()
})

test("an engine from before #2869 counts the owner's devices as those it names no Person for", () => {
  const shown = shownMembers([OWNER, MAX], "team", [
    device("arc"),
    device("arcm", MAX.person),
  ])
  expect(shown.map(({ devices }) => devices)).toEqual([1, 1])
})

test("what the caller may do is the engine's word on their row (#2869)", () => {
  const may: Pick<Member, "you" | "may"> = { you: true, may: ["read", "write"] }
  expect(youMay([OWNER, { ...MAX, ...may }], "write")).toBe(true)
  expect(youMay([OWNER, { ...MAX, ...may }], "administer")).toBe(false)
  // An engine from before #2869 says no `may`: an admin administers.
  expect(youMay([{ ...OWNER, you: true }], "administer")).toBe(true)
  expect(youMay([OWNER, { ...MAX, you: true }], "administer")).toBe(false)
})

test("the owner's own window asks their name while they have none, and no other's (ADR 0179, decision 23)", () => {
  expect(unnamedOwner([{ ...OWNER, you: true }, ANN])).toBe(true)
  expect(unnamedOwner([{ ...OWNER, you: true, name: "Roma" }])).toBe(false)
  expect(unnamedOwner([OWNER, { ...ANN, you: true }])).toBe(false)
})

test("Remove asks once, with what the member loses", () => {
  const [, ann, max] = shownMembers([OWNER, ANN, MAX], "team", [
    device("arcm", MAX.person),
  ])
  expect(removeWords(max!, "team")).toBe(
    "Remove Max? Their device loses team at once. Their own Agent accounts and GitHub token there are removed too."
  )
  expect(removeWords(ann!, "team")).toBe(
    "Remove Ann? They lose team at once. Their own Agent accounts and GitHub token there are removed too."
  )
})

test("an invitation warns of what its Person can read where they run programs, and a viewer's does not", () => {
  expect(trustWords("member", "team")).toMatch(
    /^Members run programs as team's own user/
  )
  expect(trustWords("admin", "team")).toBeDefined()
  expect(trustWords("viewer", "team")).toBeUndefined()
})

test("a viewer's invitation tells the admin that `.env` files are read too (#3418)", () => {
  expect(roleAbout("viewer", "team")).toContain(".env files too")
})
