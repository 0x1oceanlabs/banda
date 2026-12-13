import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { cardOf, inCard } from "./card"
import type { Column, Entry, Workspace } from "./model"

const entry = (id: string, kind = "a.a"): Entry => ({
  id,
  project: "p" as ProjectId,
  pane: { kind, args: {} } as PaneState,
})

const column = (
  id: string,
  entries: Entry[],
  more: Partial<Column> = {}
): Column => ({ id, entries, active: 0, ...more })

const workspace = (columns: Column[], focus = 0): Workspace => ({
  id: "w",
  columns,
  focus,
})

/** A Thread leads its Group, by its kind. */
const isThread = (one: Entry) => one.pane.kind === "agents.thread"

const said = (of: ReturnType<typeof cardOf>) =>
  of && {
    thread: of.thread?.id,
    panes: of.panes.map((pane) => pane.id),
    front: of.panes[of.front]?.id,
    focus: of.focus,
  }

test("a workspace with no Pane shows nothing", () => {
  expect(cardOf(workspace([]), isThread)).toBeUndefined()
})

test("a Pane in no Group stands alone, a Thread too, whatever stands beside it", () => {
  const task = entry("t", "agents.thread")
  const own = entry("x", "terminal.shell")
  const columns = [column("a", [task]), column("b", [own])]
  expect(said(cardOf(workspace(columns, 0), isThread))).toEqual({
    thread: undefined,
    panes: ["t"],
    front: "t",
    focus: "t",
  })
  expect(said(cardOf(workspace(columns, 1), isThread))).toEqual({
    thread: undefined,
    panes: ["x"],
    front: "x",
    focus: "x",
  })
})

test("a Group is its Agent at the left and its other Panes as tabs, the one its Deck shows in front; the Group beside it is not drawn", () => {
  const columns = [
    column("o", [entry("o1", "agents.thread")], { group: "h" }),
    column("a", [entry("t", "agents.thread")], { group: "g" }),
    column("b", [entry("x"), entry("y"), entry("z")], {
      group: "g",
      active: 1,
      display: "deck",
    }),
  ]
  // The focus on the Agent: the Deck shows the one it showed last.
  expect(said(cardOf(workspace(columns, 1), isThread))).toEqual({
    thread: "t",
    panes: ["x", "y", "z"],
    front: "y",
    focus: "t",
  })
  // The focus at the right: that Pane is in front.
  expect(said(cardOf(workspace(columns, 2), isThread))).toEqual({
    thread: "t",
    panes: ["x", "y", "z"],
    front: "y",
    focus: "y",
  })
})

test("a Group the Person arranged in more columns is tabs in the columns' order, the one in focus in front", () => {
  const columns = [
    column("a", [entry("t", "agents.thread")], { group: "g" }),
    column("b", [entry("x")], { group: "g" }),
    column("c", [entry("y"), entry("z")], { group: "g", active: 1 }),
  ]
  expect(said(cardOf(workspace(columns, 2), isThread))).toEqual({
    thread: "t",
    panes: ["x", "y", "z"],
    front: "z",
    focus: "z",
  })
  expect(said(cardOf(workspace(columns, 0), isThread))?.front).toBe("x")
})

test("with room for one side only, every Pane of the Group is a tab, the Thread first, and the one in focus is in front", () => {
  const columns = [
    column("a", [entry("t", "agents.thread")], { group: "g" }),
    column("b", [entry("x"), entry("y")], { group: "g", active: 1 }),
  ]
  expect(said(cardOf(workspace(columns, 0), isThread, true))).toEqual({
    thread: undefined,
    panes: ["t", "x", "y"],
    front: "t",
    focus: "t",
  })
  expect(said(cardOf(workspace(columns, 1), isThread, true))?.front).toBe("y")
})

test("a Group with no Thread in it is its Panes as tabs, with no Agent", () => {
  const columns = [
    column("a", [entry("x")], { group: "g" }),
    column("b", [entry("y")], { group: "g" }),
  ]
  expect(said(cardOf(workspace(columns, 1), isThread))).toEqual({
    thread: undefined,
    panes: ["x", "y"],
    front: "y",
    focus: "y",
  })
})

test("in sight in the card are the Thread's column and the front tab's, and no other column of the workspace", () => {
  const columns = [
    column("o", [entry("o1", "agents.thread")], { group: "h" }),
    column("a", [entry("t", "agents.thread")], { group: "g" }),
    column("b", [entry("x")], { group: "g" }),
    column("c", [entry("y"), entry("z")], { group: "g", active: 1 }),
    column("d", [entry("own")]),
  ]
  expect([...inCard(workspace(columns, 3), isThread)]).toEqual([
    ["o", 0],
    ["a", 1],
    ["b", 0],
    ["c", 1],
    ["d", 0],
  ])
  expect(
    [...inCard(workspace(columns, 4), isThread)].map(([, at]) => at)
  ).toEqual([0, 0, 0, 0, 1])
})
