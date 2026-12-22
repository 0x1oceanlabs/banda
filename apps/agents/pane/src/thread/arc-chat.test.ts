import type { Item } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { isPersons, liveOrbAt, orbAt } from "./arc-chat"
import type { Line } from "./timeline"

const said = (id: string, author: "person" | "agent"): Line => ({
  kind: "item",
  item: {
    id,
    at: 0,
    author: { kind: author, id: author === "agent" ? id : "me" },
    body: { kind: "message", text: id },
  } as Item,
})
const work: Line = { kind: "work", id: "work", items: [] }

test("the live face belongs only to the last run, including work before a reply", () => {
  const byTask = (item: Item) => item.id === "other"
  const lines = [said("first", "agent"), said("again", "person")]
  expect(liveOrbAt([], byTask)).toBe(0)
  expect(liveOrbAt(lines, byTask)).toBe(lines.length)
  lines.push(work, said("answer", "agent"))
  expect(liveOrbAt(lines, byTask)).toBe(2)
  lines.push(said("other", "agent"))
  expect(liveOrbAt(lines, byTask)).toBe(lines.length)
})

/** The places of `lines` the orb stands beside, with what "other" wrote
 * another Task's. */
const orbs = (lines: Line[]) =>
  lines.flatMap((line, at) =>
    orbAt(line, lines[at - 1], (item) => item.id === "other") ? [at] : []
  )

test("an Arc's orb stands beside the first of what it says or does after the Person, and no more until they write again", () => {
  expect(
    orbs([
      said("ask", "person"),
      work,
      said("reply", "agent"),
      said("more", "agent"),
      said("next", "person"),
      said("again", "person"),
      said("reply", "agent"),
    ])
  ).toEqual([1, 6])
})

test("a chat that begins with the Arc has its orb on the first line; another Task's message has none, and the Arc after it has", () => {
  expect(
    orbs([
      said("hello", "agent"),
      work,
      said("other", "agent"),
      said("reply", "agent"),
    ])
  ).toEqual([0, 3])
})

test("what comes next has the orb after the Person, and none after what the Arc did, as a turn tried again", () => {
  const next = (before: Line) => orbAt("next", before, () => false)
  expect(next(said("ask", "person"))).toBe(true)
  expect(next(work)).toBe(false)
})

test("what the Person asked for from a terminal is not the Arc's to say", () => {
  const asked = {
    kind: "item",
    item: {
      id: "asked",
      at: 0,
      author: { kind: "person", id: "me" },
      body: { kind: "question" },
    },
  } as unknown as Line
  expect(orbs([said("ask", "person"), asked, work])).toEqual([2])
  expect(isPersons(asked)).toBe(false)
})

test("only the Person's own messages leave no room for the orb", () => {
  expect(isPersons(said("ask", "person"))).toBe(true)
  expect(isPersons(said("reply", "agent"))).toBe(false)
  expect(isPersons(work)).toBe(false)
})

test("Banda's word in the chat has no orb, and the Arc after it has", () => {
  const moved = {
    kind: "item",
    item: {
      id: "moved",
      at: 0,
      author: { kind: "agent", id: "a" },
      body: { kind: "moved" },
    },
  } as unknown as Line
  expect(orbs([said("ask", "person"), moved, said("reply", "agent")])).toEqual([
    2,
  ])
})
