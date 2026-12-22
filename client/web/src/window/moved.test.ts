import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { newStores, takeLeft } from "../calls/stores"
import { keptOf } from "../tiling/arrange"
import { apply } from "../tiling/engine"
import type { Entry, Workspaces } from "../tiling/model"
import { following, wentOn } from "./moved"

const [WORK, THERE, OTHER] = [
  "a0000000-0000-4000-8000-000000000001",
  "a0000000-0000-4000-8000-000000000002",
  "a0000000-0000-4000-8000-000000000003",
] as ProjectId[]

const pane = (n: number) => `c0000000-0000-4000-8000-00000000000${n}`
const entry = (n: number, project: ProjectId, pane_: PaneState): Entry => ({
  id: pane(n),
  project,
  pane: pane_,
})
const task = (more: object = {}): PaneState => ({
  kind: "agents.task",
  args: { thread: "one", harness: "claude", title: "Feed", ...more },
})
const files: PaneState = {
  kind: "files.tree",
  args: { dir: "/work/src", open: ["a/"], selected: "a/b.ts", hidden: true },
}
const diff: PaneState = {
  kind: "git.diff",
  args: { scope: { kind: "changes" }, file: "a/b.ts", copy: "feed-1" },
}
const terminal: PaneState = {
  kind: "terminal.terminal",
  args: { terminal: "t1", shell: true, done: null },
}

/** A Thread's Group of three columns, and a column outside it. */
function shown(): Workspaces {
  const column = (n: number, entries: Entry[], group?: string) => ({
    id: `d0000000-0000-4000-8000-00000000000${n}`,
    entries,
    active: 0,
    ...(group && { group }),
  })
  const group = "e0000000-0000-4000-8000-000000000001"
  return {
    current: 0,
    list: [
      {
        id: "f0000000-0000-4000-8000-000000000001",
        focus: 0,
        columns: [
          column(1, [entry(1, WORK, task())], group),
          column(
            2,
            [
              entry(2, WORK, files),
              entry(3, WORK, diff),
              entry(4, WORK, terminal),
            ],
            group
          ),
          column(3, [entry(5, OTHER, files)], group),
          column(4, [entry(6, WORK, files)]),
        ],
      },
    ],
  }
}

const moved = { item: "one", from: WORK, to: THERE }
const placing = { scratch: () => false }

test("a moved Task's Group follows it: each Pane as its kind says, in the Task's Copy there, and a kind that says nothing stays (ADR 0150, decisions 6 and 8)", () => {
  // As the Project it went to lists it: its Copy beside its Pane.
  const there = { pane: task({ title: "Feed, on arc" }), copy: "feed-9" }
  const kept = shown()
  kept.list[0].columns[0].entries[0].pane = task({ details: false })
  const plan = following(kept, moved, there, placing)
  expect(plan?.command).toEqual({
    method: "workspaces.follow",
    params: {
      thread: "one",
      from: WORK,
      to: THERE,
      // Its own Pane, as the Project it went to lists it, with what the
      // Person set on it.
      args: { ...there.pane.args, details: false },
      panes: [
        // Files from the folder's top, in the Task's Copy there.
        { pane: pane(2), args: { dir: "", copy: "feed-9", hidden: true } },
        // The Diff's scope, of that Copy, with no file picked.
        {
          pane: pane(3),
          args: { scope: { kind: "changes" }, file: null, copy: "feed-9" },
        },
        // The terminal says nothing: it stays. Another Project's Pane in
        // the Group, and one outside it, are not the Task's to take.
      ],
      projects: [WORK, OTHER, THERE],
      leads: ["agents.task"],
    },
  })
  // The model the window draws ahead with runs it, as the engine does.
  const ran = apply(keptOf(shown()), plan!.command, pane(9))
  if (!("list" in ran)) throw new Error(ran.message)
  const projects = ran.list[0].columns.map((column) =>
    column.panes.map((one) => one.project)
  )
  expect(projects).toEqual([[THERE], [THERE, THERE, WORK], [OTHER], [WORK]])
})

test("a side tab follows only when its own Thread travelled to the same Project", () => {
  const kept = shown()
  const entries = kept.list[0].columns[1].entries
  entries[0].pane = { kind: "agents.side", args: { thread: "side" } }
  const projects = (left: (typeof moved)[]) => {
    const plan = following(kept, moved, { pane: task() }, placing, left)!
    const ran = apply(keptOf(kept), plan.command, pane(9))
    if (!("list" in ran)) throw new Error(ran.message)
    return ran.list[0].columns[1].panes.map((one) => one.project)
  }
  const side = { ...moved, item: "side" }
  expect(projects([moved])).toEqual([WORK, THERE, WORK])
  expect(projects([{ ...side, to: OTHER }, moved])).toEqual([WORK, THERE, WORK])
  expect(projects([side, moved])).toEqual([THERE, THERE, WORK])
  // The Task has already followed THERE → OTHER → WORK. Its hidden
  // tab still has both records when they return to THERE together.
  expect(
    projects([
      { ...side, from: THERE, to: OTHER },
      { ...side, from: OTHER, to: WORK },
      side,
      moved,
    ])
  ).toEqual([THERE, THERE, WORK])
  expect(
    projects([{ ...side, to: OTHER }, { ...side, from: OTHER }, moved])
  ).toEqual([THERE, THERE, WORK])
})

test("a Task that works in the folder there takes no Copy along, and one no Pane shows asks nothing", () => {
  const there = { pane: task() }
  const plan = following(shown(), moved, there, placing)
  const { panes } = plan!.command.params as { panes: { args?: object }[] }
  expect(panes.map((one) => one.args)).toEqual([
    { dir: "", hidden: true },
    { scope: { kind: "changes" }, file: null },
  ])
  // Followed already, or never shown: nothing to ask.
  expect(
    following(shown(), { ...moved, item: "two" }, there, placing)
  ).toBeUndefined()
  expect(
    following(shown(), { ...moved, from: OTHER }, there, placing)
  ).toBeUndefined()
})

test("what left a Project is kept for the window to follow, each with its Project and when it was heard", () => {
  const stores = newStores()
  takeLeft(stores, WORK, [{ item: "one", to: THERE }], 5)
  takeLeft(stores, WORK, [], 6)
  // A list read again says it anew: it is kept once.
  takeLeft(stores, WORK, [{ item: "one", to: THERE }], 7)
  expect(stores.moved.get()).toEqual([
    { item: "one", to: THERE, from: WORK, heard: 5 },
  ])
  // One that came back and left again is waited for anew, in its place.
  takeLeft(stores, WORK, [{ item: "two", to: THERE, at: 1 }], 8)
  takeLeft(stores, WORK, [{ item: "three", to: THERE }], 8)
  takeLeft(stores, WORK, [{ item: "two", to: THERE, at: 1 }], 9)
  takeLeft(stores, WORK, [{ item: "two", to: THERE, at: 2 }], 10)
  takeLeft(stores, WORK, [{ item: "two", to: THERE, at: 1 }], 11)
  // Said twice in one list, the later is the one.
  takeLeft(
    stores,
    WORK,
    [
      { item: "two", to: THERE, at: 3 },
      { item: "two", to: THERE, at: 4 },
    ],
    12
  )
  expect(stores.moved.get()).toEqual([
    { item: "one", to: THERE, from: WORK, heard: 5 },
    { item: "two", to: THERE, at: 4, from: WORK, heard: 12 },
    { item: "three", to: THERE, from: WORK, heard: 8 },
  ])
})

test("a Task that moved on while the window was closed is followed to where it stopped", () => {
  const first = { item: "one", from: WORK, to: THERE }
  expect(wentOn([first], first)).toBe(THERE)
  const on = { item: "one", from: THERE, to: OTHER }
  expect(wentOn([first, on], first)).toBe(OTHER)
  // Another Task's move, and one that leads back, take it nowhere.
  expect(wentOn([first, { ...on, item: "two" }], first)).toBe(THERE)
  expect(wentOn([first, { ...on, to: WORK }], first)).toBe(THERE)
})
