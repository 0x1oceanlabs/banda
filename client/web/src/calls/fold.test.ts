import { expect, test } from "vitest"
import type { Pull } from "@banda/contract/pulls"
import type { Listed } from "@banda/ui/pane"
import { folded } from "./fold"

const pane = { kind: "agents.task", args: {} }
const thread = (id: string, agent: string, mark: Listed["mark"]): Listed => ({
  id,
  title: id,
  mark,
  changed: 1,
  agent,
  pane,
})

test("what a module says of another's Thread goes on that Thread's row", () => {
  const stopped: Listed = {
    id: "browser:7:a1",
    title: "Fix sign-in",
    mark: "asking",
    changed: 5,
    calls: "Stopped on a tab",
    on: "a1",
    pane,
  }
  expect(
    folded([thread("t1", "a1", "done"), thread("t2", "a2", "rest"), stopped])
  ).toEqual([
    { ...thread("t1", "a1", "asking"), changed: 5, calls: "Stopped on a tab" },
    thread("t2", "a2", "rest"),
  ])
  // Its engine's word says nothing of the louder mark: the row drops it,
  // and stands by the mark (ADR 0169).
  const said = {
    ...thread("t1", "a1", "done"),
    stands: { stand: "open" } as const,
  }
  expect(folded([{ ...said }, stopped])[0].stands).toBeUndefined()
  // A quieter word keeps the Thread's own; with none, the list is as it was.
  const quiet = { ...stopped, mark: "rest" as const }
  expect(folded([thread("t1", "a1", "failed"), quiet])).toEqual([
    thread("t1", "a1", "failed"),
  ])
  const plain = [thread("t1", "a1", "done")]
  expect(folded(plain)).toBe(plain)
})

test("a child's call stays on its own card: its parent takes none of it, and what a module says of the child goes on the child's (ADR 0098, decision 24)", () => {
  const parent = thread("t1", "a1", "working")
  const child = { ...thread("t2", "a2", "asking"), parent: "t1" }
  const list = [parent, child]
  expect(folded(list)).toBe(list)
  const stopped: Listed = {
    id: "browser:7:a2",
    title: "t2",
    mark: "asking",
    changed: 5,
    calls: "Stopped on a tab",
    on: "a2",
    pane,
  }
  const idle = { ...child, mark: "rest" as const }
  expect(folded([parent, idle, stopped])).toEqual([
    parent,
    { ...child, changed: 5, calls: "Stopped on a tab" },
  ])
})

test("the pull requests a module lists of a Thread go on its row, and make no row of their own; its quiet mark leaves the Thread's (ADR 0076; ADR 0098, decision 8)", () => {
  const pull = (number: number): Pull => ({
    host: "github.com",
    repo: "o/r",
    number,
    url: `https://github.com/o/r/pull/${number}`,
    tasks: ["t1"],
    owner: "t1",
    by: "agent",
    auto_fix: true,
    need: "running",
    turn: "waiting",
  })
  const linked: Listed = {
    id: "pulls:t1",
    title: "#1061, #1062",
    mark: "rest",
    changed: 9,
    on: "a1",
    pane,
    pulls: [pull(1061), pull(1062)],
  }
  expect(
    folded([thread("t1", "a1", "done"), thread("t2", "a2", "rest"), linked])
  ).toEqual([
    { ...thread("t1", "a1", "done"), pulls: [pull(1061), pull(1062)] },
    thread("t2", "a2", "rest"),
  ])
  // On a Thread the list does not hold, they go nowhere.
  expect(folded([thread("t2", "a2", "rest"), linked])).toEqual([
    thread("t2", "a2", "rest"),
  ])
})
