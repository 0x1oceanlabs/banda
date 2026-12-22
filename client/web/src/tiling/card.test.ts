import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { dropBeside, inSight, putBeside } from "./beside"
import {
  agentStep,
  besideIn,
  cardOf,
  cardStep,
  groupLed,
  groupsOf,
  pulledBy,
  shownFrom,
  sideWhole,
  sized,
  tabMoved,
  threadFirst,
  tiled,
  tileStep,
} from "./card"
import {
  type Column,
  type Entry,
  focused,
  type Workspace,
  type Workspaces,
} from "./model"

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

/** A Group of one Pane a column, the first its Thread, with the columns
 * the view has `whole`. */
const group = (focus: number, whole: string[] = [], ids = ["c1", "c2"]) =>
  workspace(
    ids.map((id, at) =>
      column(id, [entry(id, at === 0 ? "agents.thread" : "a.a")], {
        group: "g",
        ...(whole.includes(id) && { whole: true as const }),
      })
    ),
    focus
  )

test("a side the view has whole has the card while the focus is in it, and the two sides' columns are said", () => {
  const sides = (focus: number, ...whole: string[]) =>
    cardOf(group(focus, whole), isThread)
  // The Person hid the panel: the Agent has the card, the Panes stay.
  expect(sides(0, "c1")).toMatchObject({
    whole: "agent",
    columns: { thread: "c1" },
  })
  expect(sides(0, "c1")?.panes.map((pane) => pane.id)).toEqual(["c2"])
  // The panel whole.
  expect(sides(1, "c2")?.whole).toBe("panel")
  // The card reads the column in focus alone: the view's rule took the
  // other side's back as the focus left it (`look`).
  expect(sides(1, "c1")?.whole).toBeUndefined()
  expect(sides(0, "c2")?.whole).toBeUndefined()
})

test("a column the whole screen wide is the old window's: the card reads none of it", () => {
  const full = workspace([
    column("c1", [entry("t", "agents.thread")], { group: "g", full: true }),
    column("c2", [entry("a")], { group: "g", full: true }),
  ])
  expect(cardOf(full, isThread)?.whole).toBeUndefined()
  expect(cardOf({ ...full, focus: 1 }, isThread)?.whole).toBeUndefined()
})

test("with one side only, no side is whole: an Agent alone, a Pane alone, and a window with room for one", () => {
  expect(cardOf(group(0, ["c1"], ["c1"]), isThread)?.whole).toBeUndefined()
  expect(
    cardOf(workspace([column("c1", [entry("a")], { whole: true })]), isThread)
      ?.whole
  ).toBeUndefined()
  expect(cardOf(group(0, ["c1"]), isThread, true)?.whole).toBeUndefined()
})

test("the side panel's buttons and the key end in one change of the view: the side in focus whole, or back", () => {
  const after = (w: Workspace) => {
    const all = { list: [w], current: 0 }
    const next = sideWhole(all)
    return next === all ? "as it was" : cardOf(next.list[0], isThread)?.whole
  }
  // ◨ hides the panel, and shows it: the focus on the Thread.
  expect(after(group(0))).toBe("agent")
  expect(after(group(0, ["c1"]))).toBeUndefined()
  // ⤢ gives the panel the card, and back: the focus on the Pane in front.
  expect(after(group(1))).toBe("panel")
  expect(after(group(1, ["c2"]))).toBeUndefined()
  // An Agent alone has no side to hide, nor a Pane in no Group.
  expect(after(group(0, [], ["c1"]))).toBe("as it was")
  expect(after(workspace([column("c1", [entry("a")])]))).toBe("as it was")
})

test("a Thread and a Pane the Person stacked in one column have no side to make whole: one column's fact cannot say which", () => {
  for (const active of [0, 1]) {
    const stacked = cardOf(
      workspace([
        column("c1", [entry("t", "agents.thread"), entry("a")], {
          group: "g",
          active,
          whole: true,
        }),
      ]),
      isThread
    )
    expect(stacked?.columns).toBeUndefined()
    expect(stacked?.whole).toBeUndefined()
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
  expect(sized("c1", "0.552").command).toEqual({
    method: "workspaces.size",
    params: { column: "c1", width: "0.552" },
  })
  expect(sized("c1").command).toEqual({
    method: "workspaces.size",
    params: { column: "c1" },
  })
})

test("the key steps the Agent's column round the set widths the card has room for, whatever has the focus, and the one that widens stops at the ends (#2742, row 53; #4222)", () => {
  const STEPS = ["1/3", "1/2", "2/3", "1"]
  // A card of 1400 px: the Agent 340 at least, the panel 320.
  const wide = { share: 0.45, least: 340 / 1400, most: 1080 / 1400 }
  const step = (
    width?: string,
    {
      by = 1,
      room = wide,
      wrap = true,
      ...more
    }: Partial<Parameters<typeof state>[0]> & {
      by?: 1 | -1
      room?: typeof wide
      wrap?: boolean
    } = {}
  ) =>
    agentStep(
      state({ width, ...more }),
      isThread,
      room && { ...room, scale: 1400 },
      { presets: STEPS },
      by,
      wrap
    )?.command
  function state({
    width,
    focus = 0,
    whole,
  }: {
    width?: string
    focus?: number
    whole?: boolean
  }): Workspaces {
    const on = (c: number) => (c === focus && whole ? { whole } : {})
    const columns = [
      column("c1", [entry("t", "agents.thread")], {
        group: "g",
        ...(width !== undefined && { width }),
        ...on(0),
      }),
      column("c2", [entry("a")], { group: "g", ...on(1) }),
    ]
    return { list: [workspace(columns, focus)], current: 0 }
  }
  const to = (width: string) => ({
    method: "workspaces.size",
    params: { column: "c1", width },
  })
  expect(step("1/3")).toEqual(to("1/2"))
  expect(step("1/2")).toEqual(to("2/3"))
  // Past the last, the first; never "1", which leaves the panel no room.
  expect(step("2/3")).toEqual(to("1/3"))
  expect(step("1/3", { by: -1 })).toEqual(to("2/3"))
  // Wider and narrower stop at the ends.
  expect(step("1/2", { wrap: false })).toEqual(to("2/3"))
  expect(step("2/3", { wrap: false })).toBeUndefined()
  expect(step("1/3", { by: -1, wrap: false })).toBeUndefined()
  // The look's own width, or one dragged between two: the next past it.
  expect(step()).toEqual(to("1/2"))
  expect(step(undefined, { by: -1 })).toEqual(to("1/3"))
  expect(step("0.58")).toEqual(to("2/3"))
  // A share kept to three places is at its set width, not short of it.
  expect(step("0.333")).toEqual(to("1/2"))
  // The focus in the panel: the Agent's column all the same.
  expect(step("1/3", { focus: 1 })).toEqual(to("1/2"))
  // A narrow card has no room for 1/3, and one with room for a single
  // set width goes nowhere from it.
  const narrow = { share: 0.5, least: 340 / 900, most: 580 / 900 }
  expect(step("1/2", { room: narrow })).toBeUndefined()
  expect(step("0.6", { room: narrow })).toEqual(to("1/2"))
  // Dragged, it holds at one from 14 px off, but never past a least, and
  // at none where the look holds nothing.
  const room = { ...wide, share: 0.5, scale: 1400 }
  const pull = (by: number, snap = 8) => pulledBy(room, by, STEPS, snap)
  expect([-220, 13, 15, 245, 900].map((by) => pull(by))).toEqual([
    "1/3",
    "1/2",
    "0.511",
    "2/3",
    "0.771",
  ])
  expect(pull(13, 0)).toBe("0.509")
  // One side whole: no border shows, so nothing moves unseen.
  expect(step("1/3", { whole: true })).toBeUndefined()
})

test("the split panel's upper tile keeps its share of the panel, and a key steps the tile in focus through the set heights the panel has room for, never round (#4201)", () => {
  const HEIGHTS = ["1/3", "1/2", "2/3"]
  const state = (focus: number, height?: string, lower = true): Workspaces => {
    const columns = [
      column("c1", [entry("t", "agents.thread")], { group: "g" }),
      column("c2", [entry("a")], {
        group: "g",
        ...(height !== undefined && { height }),
      }),
      ...(lower ? [column("c3", [entry("b")], { group: "g" })] : []),
    ]
    return { list: [workspace(columns, focus)], current: 0 }
  }
  // The card reads it from the upper tile's column, only while there are two.
  const shown = cardOf(state(1, "1/3").list[0]!, isThread)
  expect([shown?.columns, shown?.height]).toEqual([
    { thread: "c1", upper: "c2" },
    1 / 3,
  ])
  const alone = cardOf(state(1, "1/3", false).list[0]!, isThread)
  expect([alone?.columns, alone?.height]).toEqual([{ thread: "c1" }, undefined])
  // A panel of 700 px under its tabs, each tile 140 at least.
  const room = { share: 0.5, least: 0.2, most: 0.8, scale: 700 }
  const step = (focus: number, by: 1 | -1, height?: string, at = room) =>
    tileStep(state(focus, height), isThread, at, { heights: HEIGHTS }, by)
      ?.command
  const to = (height: string) => tiled("c2", height).command
  // The upper tile in focus: taller is down, shorter up.
  expect(step(1, 1)).toEqual(to("2/3"))
  expect(step(1, -1)).toEqual(to("1/3"))
  // The lower tile taller is the upper one shorter.
  expect(step(2, 1)).toEqual(to("1/3"))
  expect(step(2, -1, "1/3")).toEqual(to("1/2"))
  // At the end it stops.
  expect(step(2, 1, "1/3")).toBeUndefined()
  expect(step(1, 1, "2/3")).toBeUndefined()
  // A panel with room for halves only goes nowhere from them.
  expect(
    step(1, 1, undefined, { ...room, least: 0.4, most: 0.6 })
  ).toBeUndefined()
  // The Agent in focus, or one tile alone: nothing.
  expect(step(0, 1)).toBeUndefined()
  expect(
    tileStep(
      state(1, undefined, false),
      isThread,
      room,
      { heights: HEIGHTS },
      1
    )
  ).toBeUndefined()
  expect(tiled("c2").command).toEqual({
    method: "workspaces.tile_height",
    params: { column: "c2" },
  })
})

/** A Task's Group: its Thread, and each column of Panes beside it, with
 * the focus on column `focus`. */
const split = (focus: number, ...right: string[][]): Workspaces => ({
  list: [
    workspace(
      [
        column("ct", [entry("t", "agents.thread")], { group: "g" }),
        ...right.map((ids, c) =>
          column(
            `c${c}`,
            ids.map((id) => entry(id)),
            { group: "g" }
          )
        ),
      ],
      focus
    ),
  ],
  current: 0,
})

test("the panel is one tile or two: the Group's first column beside the Agent, and every column after it (#2742, rows 39 and 40)", () => {
  const tiles = (state: Workspaces, one = false) =>
    cardOf(state.list[0], isThread, one)?.tiles.map(({ panes, front }) => [
      panes.map((pane) => pane.id).join(" "),
      panes[front].id,
    ])
  expect(tiles(split(0, ["a", "b"]))).toEqual([["a b", "a"]])
  expect(tiles(split(2, ["a", "b"], ["c"]))).toEqual([
    ["a b", "a"],
    ["c", "c"],
  ])
  // A Group the Person arranged in more columns keeps them all.
  expect(tiles(split(0, ["a"], ["b"], ["c", "d"]))).toEqual([
    ["a", "a"],
    ["b c d", "b"],
  ])
  expect(tiles(split(3, ["a"], ["b"], ["c", "d"]))?.[1]).toEqual(["b c d", "c"])
  // With room for one side every Pane is a tab of one row, and the
  // Agent alone has no tile.
  expect(tiles(split(0, ["a"], ["b"]), true)).toEqual([["t a b", "t"]])
  expect(tiles(split(0))).toEqual([])
  // A Thread beside is the upper's last tab.
  const beside = cardOf(split(0, ["a"], ["b"]).list[0], isThread, false, {
    beside: entry("u", "agents.thread"),
  })
  expect(beside?.tiles.map((tile) => tile.panes.map((one) => one.id))).toEqual([
    ["a", "u"],
    ["b"],
  ])
})

test("what stands stacked with the Agent's Thread is the upper tile's, and splits nothing", () => {
  const { list, current } = split(1, ["a", "b"])
  const [own, ...beside] = list[0].columns
  const stacked = { ...own, entries: [...own.entries, entry("s")] }
  const workspace = { ...list[current], columns: [stacked, ...beside] }
  const tiles = cardOf(workspace, isThread)?.tiles
  expect(tiles?.map(({ panes }) => panes.map(({ id }) => id))).toEqual([
    ["s", "a", "b"],
  ])
  // Put beside its own column it would leave the Group.
  const state = { list: [workspace], current: 0 } as unknown as Workspaces
  expect(tabMoved(state, isThread, "s", "below")).toBeUndefined()
  expect(tabMoved(state, isThread, "a", "below")).toMatchObject({ want: "a" })
  // Nor does a tab put right after it join the Agent's column.
  expect(
    tabMoved(state, isThread, "b", { tile: 0, at: 1 })?.command
  ).toMatchObject({
    params: { place: { to: "stack", column: "c0", index: 0 } },
  })
})

test("a lower tile of more columns keeps the tab the focus was in last as the focus leaves it (#3879)", () => {
  const front = (focus: number, trail?: string[]) => {
    const [workspace] = split(focus, ["a"], ["b"], ["c", "d"]).list
    const card = cardOf({ ...workspace, trail }, isThread)
    return card?.tiles[1].panes[card.tiles[1].front].id
  }
  expect(front(1, ["b", "c", "a"])).toBe("c")
  expect(front(1, ["c", "b", "a"])).toBe("b")
  // Never there, its first column's; in it, the focus says.
  expect(front(1, ["t", "a"])).toBe("b")
  expect(front(2, ["c"])).toBe("b")
})

test("a Pane the old window let stand before the Thread goes after it once, so the card's sides are the view's (#3879)", () => {
  const stood = split(1, ["a"], ["b"])
  expect(threadFirst(stood, isThread)).toBeUndefined()
  const [workspace] = stood.list
  const [own, a, b] = workspace.columns
  const other = column("x", [entry("x")])
  const mixed = {
    ...stood,
    list: [{ ...workspace, columns: [other, a, own, b], focus: 1 }],
  }
  expect(threadFirst(mixed, isThread)).toEqual({
    command: {
      method: "workspaces.move_column",
      params: { column: "ct", workspace: workspace.id, index: 1 },
    },
  })
  // A Pane in no Group has no Thread to put first.
  const alone = { ...mixed, list: [{ ...mixed.list[0], focus: 0 }] }
  expect(threadFirst(alone, isThread)).toBeUndefined()
  // The host's Group alone matters, never the tab's own (#4919).
  const host = { ...workspace, id: "h", columns: [column("ch", [entry("h")])] }
  const beside = {
    ...mixed,
    list: [{ ...mixed.list[0], focus: 2 }, host],
    beside: [{ host: "h", thread: "t" }],
  }
  expect(threadFirst(beside, isThread)).toBeUndefined()
  const guest = column("guest", [entry("u", "agents.thread")], { group: "U" })
  expect(
    threadFirst(
      {
        list: [mixed.list[0], { ...host, columns: [guest], focus: 0 }],
        current: 1,
        beside: [{ host: "t", thread: "u" }],
      },
      isThread
    )
  ).toEqual(threadFirst(mixed, isThread))
})

test("the panel whole is whole with the focus in either tile, and Alt+F there gives it back", () => {
  const whole = sideWhole(split(1, ["a"], ["b"]))
  const card = (state: Workspaces) => cardOf(state.list[0], isThread)?.whole
  expect(card(whole)).toBe("panel")
  const lower = { ...whole, list: [{ ...whole.list[0], focus: 2 }] }
  expect(card(lower)).toBe("panel")
  expect(card(sideWhole(lower))).toBeUndefined()
  expect(card(sideWhole(split(0, ["a"], ["b"])))).toBe("agent")
})

test("a tab is put before another, into the other tile or below, by the engine's own moves, and where it stands asks nothing (rows 39 to 41)", () => {
  const two = split(1, ["a", "b", "c"], ["d", "e"])
  const put = (
    state: Workspaces,
    tab: string,
    spot: Parameters<typeof tabMoved>[3]
  ) => {
    const plan = tabMoved(state, isThread, tab, spot)
    if (plan) expect(plan).toMatchObject({ want: tab })
    const { command } = plan ?? {}
    if (command && command.method !== "workspaces.move_pane") throw command
    return command?.params.place
  }
  const stack = (column: string, index: number) => ({
    to: "stack",
    column,
    index,
  })
  // Along its row, counted without it.
  expect(put(two, "a", { tile: 0, at: 1 })).toEqual(stack("c0", 1))
  expect(put(two, "c", { tile: 0, at: 0 })).toEqual(stack("c0", 0))
  expect(put(two, "b", { tile: 0, at: 1 })).toBeUndefined()
  // To the other row, and past its last.
  expect(put(two, "a", { tile: 1, at: 1 })).toEqual(stack("c1", 1))
  expect(put(two, "d", { tile: 0, at: 9 })).toEqual(stack("c0", 3))
  // Below, beside another of its own column; not while there is a lower
  // tile, nor for the panel's only tab.
  const one = split(1, ["a", "b"])
  expect(put(one, "a", "below")).toEqual({
    to: "beside",
    pane: "b",
    side: "right",
  })
  expect(put(one, "b", "below")).toMatchObject({ pane: "a" })
  expect(put(two, "a", "below")).toBeUndefined()
  expect(put(split(1, ["a"]), "a", "below")).toBeUndefined()
  // A lower tile of more columns: into the one its neighbour is in.
  const more = split(1, ["a"], ["b"], ["c", "d"])
  expect(put(more, "a", { tile: 1, at: 2 })).toEqual(stack("c2", 1))
  expect(put(more, "a", { tile: 1, at: 0 })).toEqual(stack("c1", 0))
  // The Agent's Thread is no tab.
  expect(put(two, "t", { tile: 0, at: 0 })).toBeUndefined()
})

/** Two Tasks on one workspace, each a Group: A with its Files, B alone;
 * the focus on A's Thread. */
function twoTasks(focus = 0): Workspaces {
  const columns = [
    column("a", [entry("ta", "agents.thread")], { group: "A" }),
    column("af", [entry("files")], { group: "A" }),
    column("b", [entry("tb", "agents.thread")], { group: "B" }),
  ]
  return { list: [workspace(columns, focus)], current: 0 }
}

const drawn = (state: Workspaces) => {
  const at = besideIn(state, isThread)
  return said(cardOf(at.workspace, isThread, false, at))
}

test.each([
  { across: false, panel: false },
  { across: false, panel: true },
  { across: true, panel: false },
  { across: true, panel: true },
])(
  "B as a tab fills A's panel and gives it back, across workspaces: $across, B has a panel: $panel (#4919)",
  ({ across, panel }) => {
    const { columns } = twoTasks().list[0]
    const host = columns.slice(0, 2)
    const other = columns.slice(2)
    if (panel) other.push(column("bf", [entry("bfiles")], { group: "B" }))
    const state = putBeside(
      across
        ? {
            list: [workspace(host), { ...workspace(other), id: "v" }],
            current: 1,
          }
        : { list: [workspace([...host, ...other], 2)], current: 0 },
      "ta",
      "tb"
    )
    const shown = (s: Workspaces) => {
      const at = besideIn(s, isThread)
      return cardOf(at.workspace, isThread, false, at)
    }
    expect(sideWhole(state, false)).toBe(state)
    const full = sideWhole(state)
    expect(shown(full)).toMatchObject({ whole: "panel", focus: "tb" })
    expect(full.list[0].columns[1].whole).toBe(true)
    expect(full.list[full.current].columns.slice(-other.length)).toEqual(other)
    const back = sideWhole(full)
    expect(shown(back)?.whole).toBeUndefined()
    expect(focused(back)?.id).toBe("tb")
  }
)

test("a Thread put beside another's is that card's last tab; the focus on it keeps the card, it in front", () => {
  const state = putBeside(twoTasks(), "ta", "tb")
  expect(drawn(state)).toEqual({
    thread: "ta",
    panes: ["files", "tb"],
    front: "files",
    focus: "ta",
  })
  // The focus gone to it, by its tab: the same card, it in front.
  expect(drawn({ ...state, list: [{ ...state.list[0], focus: 2 }] })).toEqual({
    thread: "ta",
    panes: ["files", "tb"],
    front: "tb",
    focus: "tb",
  })
})

test("with no pair each Thread has its own card; the pair taken out from its tab, the focus goes back to the card it stood in", () => {
  expect(drawn(twoTasks(2))).toEqual({
    thread: "tb",
    panes: [],
    front: undefined,
    focus: "tb",
  })
  const back = dropBeside(putBeside(twoTasks(2), "ta", "tb"), "tb")
  expect(back.beside).toEqual([])
  expect(drawn(back)).toEqual({
    thread: "ta",
    panes: ["files"],
    front: "files",
    focus: "ta",
  })
  // The focus on the host, it stays there.
  const away = dropBeside(putBeside(twoTasks(), "ta", "tb"), "tb")
  expect(drawn(away)?.focus).toBe("ta")
})

test("a Pane takes the focus where it is in sight: on the workspace on screen, or in the card a Thread beside shows", () => {
  // B's Thread on a workspace of its own, beside A's.
  const a = twoTasks()
  const b = workspace(
    [column("b", [entry("tb", "agents.thread")], { group: "B" })],
    0
  )
  const state = putBeside(
    {
      ...a,
      list: [{ ...a.list[0], columns: a.list[0].columns.slice(0, 2) }, b],
    },
    "ta",
    "tb"
  )
  expect(inSight(state, "files")).toBe(true)
  expect(inSight(state, "tb")).toBe(true)
  // Its tab in front, the focus on B's workspace: A's Group stays in sight.
  const there = { ...state, current: 1 }
  expect(inSight(there, "files")).toBe(true)
  expect(inSight({ ...there, beside: [] }, "files")).toBe(false)
  // What acts on the Group in focus, as a reopen, acts on A's then.
  expect(focused(shownFrom(there))?.id).toBe("ta")
  expect(shownFrom(there).beside).toEqual(there.beside)
  // Another Task's card in front: B is in no card that shows.
  const c = column("c", [entry("tc", "agents.thread")], { group: "C" })
  const away = {
    ...state,
    list: [
      { ...state.list[0], columns: [...state.list[0].columns, c], focus: 2 },
      b,
    ],
  }
  expect(inSight(away, "tb")).toBe(false)
})

test("the overview's Groups: every workspace's, each with its lead and Panes, a Pane in no Group alone, and where the focus is", () => {
  const second = workspace([column("t", [entry("term")])])
  const state = { ...twoTasks(1), list: [...twoTasks(1).list, second] }
  const said = groupsOf(state, isThread).map(({ lead, panes, on }) => ({
    lead: lead?.id,
    panes: panes.map((pane) => pane.id),
    on,
  }))
  expect(said).toEqual([
    { lead: "ta", panes: ["files"], on: true },
    { lead: "tb", panes: [], on: false },
    { lead: undefined, panes: ["term"], on: false },
  ])
})

test("a Thread beside another's in its Group is a Task of the overview's own, with no Pane", () => {
  const columns = [
    column("a", [entry("ta", "agents.thread")], { group: "A" }),
    column("af", [entry("files")], { group: "A" }),
    column("ab", [entry("tb", "agents.thread")], { group: "A" }),
  ]
  const state = { list: [workspace(columns, 2)], current: 0 }
  expect(
    groupsOf(state, isThread).map(({ lead, panes, on }) => [
      lead?.id,
      panes.map((pane) => pane.id),
      on,
    ])
  ).toEqual([
    ["ta", ["files"], false],
    ["tb", [], true],
  ])
})

test("the arrows go between the Agent and the tab in front, and up and down the tabs of both tiles, stop at the ends and never leave the Group (#3927)", () => {
  const thread = entry("t", "agents.thread")
  const g = { group: "g" }
  const columns = [
    column("other", [entry("o", "agents.thread")], { group: "f" }),
    column("agent", [thread], g),
    column("deck", [entry("a"), entry("b")], { ...g, active: 1 }),
    column("low", [entry("c")], g),
    column("after", [entry("z", "agents.thread")], { group: "h" }),
  ]
  const start: Workspaces = { list: [workspace(columns, 1)], current: 0 }
  type Way = Parameters<typeof cardStep>[2]
  const walk = (state: Workspaces, ...ways: Way[]) =>
    ways.reduce((now, way) => cardStep(now, isThread, way), state)
  const at = (...ways: Way[]) => focused(walk(start, ...ways))?.id
  // To the tab in front, not the first, and straight back from any.
  expect(at("right")).toBe("b")
  expect(at("right", "left")).toBe("t")
  expect(at("right", "down", "left")).toBe("t")
  // The tabs in their order, the lower tile's after the upper's.
  expect(at("right", "up")).toBe("a")
  expect(at("right", "down")).toBe("c")
  expect(at("right", "down", "up")).toBe("b")
  // The ends, where nothing changes; no other Group's Thread is reached.
  expect(walk(start, "left")).toBe(start)
  expect(walk(start, "up")).toBe(start)
  expect(walk(start, "down")).toBe(start)
  const first = walk(start, "right", "up")
  expect(walk(first, "up")).toBe(first)
  expect(walk(first, "right")).toBe(first)
  const last = walk(start, "right", "down")
  expect(walk(last, "down")).toBe(last)
  // With room for one side the Agent is the first tab of the one row.
  const row = (from: Workspaces, ...ways: Way[]) =>
    focused(ways.reduce((now, way) => cardStep(now, isThread, way, true), from))
      ?.id
  expect(row(start, "right")).toBe("a")
  expect(row(start, "down", "down", "right")).toBe("c")
  expect(row(start, "down", "down", "left", "up")).toBe("t")
  expect(row(start, "left")).toBe("t")
  // A Thread beside is a tab as the others, the last of the upper tile.
  const pair = { host: "t", thread: "z" }
  const beside = { ...start, beside: [pair] } as Workspaces
  const on = (...ways: Way[]) => focused(walk(beside, ...ways))?.id
  expect(on("right", "down")).toBe("z")
  expect(on("right", "down", "down")).toBe("c")
  expect(on("right", "down", "left")).toBe("t")
})

test("a Pane in no Group, and an Agent with no Pane beside it, have nowhere to step (#3927)", () => {
  const alone = (one: Column): Workspaces => ({
    list: [workspace([one, column("b", [entry("y")])])],
    current: 0,
  })
  for (const state of [
    alone(column("a", [entry("x")])),
    alone(column("a", [entry("t", "agents.thread")], { group: "g" })),
  ])
    for (const way of ["left", "right", "up", "down"] as const)
      expect(cardStep(state, isThread, way)).toBe(state)
})

test("only the Task's Agent leads its Group of Panes (#4263)", () => {
  const state = twoTasks()
  expect(groupLed(state, "ta", isThread)?.panes.map(({ id }) => id)).toEqual([
    "files",
  ])
  expect(groupLed(state, "files", isThread)).toBeUndefined()
  expect(groupLed(state, "tb", isThread)?.panes).toEqual([])
})
