import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { resized } from "./arrange"
import { cardOf, sided } from "./card"
import { type Column, type Entry, maximize, type Workspace } from "./model"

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
  // The Group's Thread is its lead wherever it stands, and only it: a
  // second Thread in the Group is a tab as any other.
  expect(cardOf(workspace(columns, 0), isThread, true)?.lead?.id).toBe("t")
  expect(cardOf(workspace(columns, 0), isThread)?.lead?.id).toBe("t")
  const two = [
    column("a", [entry("t", "agents.thread")], { group: "g" }),
    column("b", [entry("u", "agents.thread"), entry("x")], { group: "g" }),
  ]
  expect(cardOf(workspace(two, 1), isThread)?.lead?.id).toBe("t")
  expect(cardOf(workspace([column("d", [entry("own")])]), isThread)?.lead).toBe(
    undefined
  )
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

test("a side whose column is the whole screen wide has the card while the focus is in it, and the columns to ask are said", () => {
  const sides = (full: "agent" | "panel" | "both", focus: number) =>
    cardOf(
      workspace(
        [
          column("c1", [entry("t", "agents.thread")], {
            group: "g",
            ...(full !== "panel" && { full: true }),
          }),
          column("c2", [entry("a"), entry("b")], {
            group: "g",
            active: 1,
            ...(full !== "agent" && { full: true }),
          }),
        ],
        focus
      ),
      isThread
    )
  // The Person hid the panel: the Agent has the card, the Panes stay.
  expect(sides("agent", 0)).toMatchObject({
    whole: "agent",
    columns: { thread: "c1", panel: "c2" },
  })
  expect(sides("agent", 0)?.panes.map((pane) => pane.id)).toEqual(["a", "b"])
  // A Pane the Person goes to shows beside the Agent.
  expect(sides("agent", 1)?.whole).toBeUndefined()
  // The panel whole, and the Agent beside it again once the focus is its.
  expect(sides("panel", 1)?.whole).toBe("panel")
  expect(sides("panel", 0)?.whole).toBeUndefined()
  expect(sides("both", 0)?.whole).toBe("agent")
  expect(sides("both", 1)?.whole).toBe("panel")
})

test("with one side only, no side is whole: an Agent alone, a Pane alone, and a window with room for one", () => {
  const alone = column("c1", [entry("t", "agents.thread")], {
    group: "g",
    full: true,
  })
  expect(cardOf(workspace([alone]), isThread)?.whole).toBeUndefined()
  expect(
    cardOf(workspace([column("c1", [entry("a")], { full: true })]), isThread)
      ?.whole
  ).toBeUndefined()
  const beside = column("c2", [entry("a")], { group: "g" })
  expect(cardOf(workspace([alone, beside]), isThread, true)?.whole).toBe(
    undefined
  )
})

test("the side panel's buttons and the key end in one call: the column of the side in focus the whole screen wide, or back", () => {
  const group = (focus: number, full?: "c1" | "c2") =>
    workspace(
      [
        column("c1", [entry("t", "agents.thread")], {
          group: "g",
          ...(full === "c1" && { full: true }),
        }),
        column("c2", [entry("a")], {
          group: "g",
          ...(full === "c2" && { full: true }),
        }),
      ],
      focus
    )
  // The key, as `column.maximize` runs it on the column in focus.
  const key = (w: Workspace) => {
    const all = { list: [w], current: 0 }
    return resized(all, maximize(all))?.command
  }
  // ◨ hides the panel, and shows it: the Thread's column.
  expect(sided("c1", true).command).toEqual(key(group(0)))
  expect(sided("c1", false).command).toEqual(key(group(0, "c1")))
  // ⤢ gives the panel the card, and back: the column of the Pane in front.
  expect(sided("c2", true).command).toEqual(key(group(1)))
  expect(sided("c2", false).command).toEqual(key(group(1, "c2")))
})

test("a side the Person left is whole no more: every column still the whole screen wide but the one in focus is given back", () => {
  const group = (focus: number, full: string[], one = false) =>
    cardOf(
      workspace(
        ["c1", "c2", "c3"].map((id, at) =>
          column(id, [entry(id, at === 0 ? "agents.thread" : "a.a")], {
            group: "g",
            ...(full.includes(id) && { full: true }),
          })
        ),
        focus
      ),
      isThread,
      one
    )?.left
  // The panel was hidden, and the Person went to a Pane of it: back at
  // the Agent, it is shown still.
  expect(group(1, ["c1"])).toEqual(["c1"])
  // The panel was whole, and the Person hid it or went to the Agent.
  expect(group(0, ["c2", "c3"])).toEqual(["c2", "c3"])
  // Another tab's column: whole lasts while the focus stays in its own.
  expect(group(2, ["c1", "c2", "c3"])).toEqual(["c1", "c2"])
  // The side in focus keeps the card, and nothing is asked with none whole.
  expect(group(0, ["c1"])).toEqual([])
  expect(group(1, [])).toEqual([])
  // With room for one side, a column's width is the old window's alone.
  expect(group(1, ["c1"], true)).toEqual([])
})

test("a Thread and a Pane the Person stacked in one column have no side to make whole: one column's fact cannot say which", () => {
  const stacked = (active: number) =>
    cardOf(
      workspace([
        column("c1", [entry("t", "agents.thread"), entry("a")], {
          group: "g",
          active,
          full: true,
        }),
      ]),
      isThread
    )
  for (const active of [0, 1]) {
    expect(stacked(active)?.columns).toBeUndefined()
    expect(stacked(active)?.whole).toBeUndefined()
    expect(stacked(active)?.left).toEqual([])
  }
})
