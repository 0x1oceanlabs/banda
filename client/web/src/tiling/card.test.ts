import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { expect, test, vi } from "vitest"
import { resized } from "./arrange"
import { cardOf, givenBack, sided, sized } from "./card"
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

/** A Group of a Thread's column and a column for each other id, the
 * `full` ones the whole screen wide. */
const group = (focus: number, full: string[] = [], ids = ["c1", "c2"]) =>
  workspace(
    ids.map((id, at) =>
      column(id, [entry(id, at === 0 ? "agents.thread" : "a.a")], {
        group: "g",
        full: full.includes(id) || undefined,
      })
    ),
    focus
  )

test("a side whose column is the whole screen wide has the card while the focus is in it, and the columns to ask are said", () => {
  const sides = (focus: number, ...full: string[]) =>
    cardOf(group(focus, full), isThread)
  // The Person hid the panel: the Agent has the card, the Panes stay.
  expect(sides(0, "c1")).toMatchObject({
    whole: "agent",
    columns: { thread: "c1", panel: "c2" },
  })
  expect(sides(0, "c1")?.panes.map((pane) => pane.id)).toEqual(["c2"])
  // A Pane the Person goes to shows beside the Agent.
  expect(sides(1, "c1")?.whole).toBeUndefined()
  // The panel whole, and the Agent beside it again once the focus is its.
  expect(sides(1, "c2")?.whole).toBe("panel")
  expect(sides(0, "c2")?.whole).toBeUndefined()
  expect(sides(0, "c1", "c2")?.whole).toBe("agent")
  expect(sides(1, "c1", "c2")?.whole).toBe("panel")
})

test("with one side only, no side is whole: an Agent alone, a Pane alone, and a window with room for one", () => {
  expect(cardOf(group(0, ["c1"], ["c1"]), isThread)?.whole).toBeUndefined()
  expect(
    cardOf(workspace([column("c1", [entry("a")], { full: true })]), isThread)
      ?.whole
  ).toBeUndefined()
  expect(cardOf(group(0, ["c1"]), isThread, true)?.whole).toBeUndefined()
})

test("the side panel's buttons and the key end in one call: the column of the side in focus the whole screen wide, or back", () => {
  // The key, as `column.maximize` runs it on the column in focus.
  const key = (w: Workspace) => {
    const all = { list: [w], current: 0 }
    return resized(all, maximize(all))?.command
  }
  // ◨ hides the panel, and shows it: the Thread's column.
  expect(sided("c1", true).command).toEqual(key(group(0)))
  expect(sided("c1", false).command).toEqual(key(group(0, ["c1"])))
  // ⤢ gives the panel the card, and back: the column of the Pane in front.
  expect(sided("c2", true).command).toEqual(key(group(1)))
  expect(sided("c2", false).command).toEqual(key(group(1, ["c2"])))
})

test("a column the whole screen wide that the card shows as no side whole is given back", () => {
  const left = (focus: number, full: string[], one = false) =>
    cardOf(group(focus, full, ["c1", "c2", "c3"]), isThread, one)?.left
  // The panel was hidden, and the Person went to a Pane of it: back at
  // the Agent, it is shown still.
  expect(left(1, ["c1"])).toEqual(["c1"])
  // The panel was whole, and the Person hid it or went to the Agent.
  expect(left(0, ["c2", "c3"])).toEqual(["c2", "c3"])
  // Another tab's column: whole lasts while the focus stays in its own.
  expect(left(2, ["c1", "c2", "c3"])).toEqual(["c1", "c2"])
  // The side in focus keeps the card, and nothing is asked with none whole.
  expect(left(0, ["c1"])).toEqual([])
  expect(left(1, [])).toEqual([])
  // An Agent alone has no side to hide: a Pane that comes beside it later
  // is not hidden by a width nobody saw.
  expect(cardOf(group(0, ["c1"], ["c1"]), isThread)?.left).toEqual(["c1"])
  // With room for one side, and with no Agent, a column's width is the
  // old window's alone.
  expect(left(1, ["c1"], true)).toEqual([])
  expect(
    cardOf(workspace([column("c1", [entry("a")], { full: true })]), isThread)
      ?.left
  ).toEqual([])
})

test("a Thread and a Pane the Person stacked in one column have no side to make whole: one column's fact cannot say which", () => {
  for (const active of [0, 1]) {
    const stacked = cardOf(
      workspace([
        column("c1", [entry("t", "agents.thread"), entry("a")], {
          group: "g",
          active,
          full: true,
        }),
      ]),
      isThread
    )
    expect(stacked?.columns).toBeUndefined()
    expect(stacked?.whole).toBeUndefined()
    expect(stacked?.left).toEqual(["c1"])
  }
  // Nor a width for the Agent's side: the column's is the two sides'.
  expect(
    cardOf(
      workspace([
        column("c1", [entry("t", "agents.thread"), entry("a")], {
          group: "g",
          width: "1/2",
        }),
      ]),
      isThread
    )?.width
  ).toBeUndefined()
})

test("the Agent's column is as wide as the Person sized the Thread's column, a share of the card; left alone, the look's", () => {
  const sized = (width?: string) =>
    cardOf(
      workspace([
        column("c1", [entry("t", "agents.thread")], {
          group: "g",
          ...(width !== undefined && { width }),
        }),
        column("c2", [entry("a")], { group: "g", width: "1/3" }),
      ]),
      isThread
    )?.width
  expect(sized()).toBeUndefined()
  expect(sized("1/2")).toBe(0.5)
  expect(sized("0.417")).toBe(0.417)
})

test("the border asks for the Agent's column a share of the card wide, in the engine's words, and with none for the look's own", () => {
  expect(sized("c1", 0.552).command).toEqual({
    method: "workspaces.size",
    params: { column: "c1", width: "0.552" },
  })
  expect(sized("c1").command).toEqual({
    method: "workspaces.size",
    params: { column: "c1" },
  })
})

test("a column the card gives back by itself is asked as the buttons ask, and one the engine refuses is said, so it is asked no more", () => {
  const stop = vi.fn()
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
  const plan = givenBack("c1", stop)
  expect(plan.command).toEqual(sided("c1", false).command)
  expect(stop).not.toHaveBeenCalled()
  plan.refused?.(new Error("no such column"))
  expect(stop).toHaveBeenCalledOnce()
  expect(warn).toHaveBeenCalledOnce()
  warn.mockRestore()
})
