/** The Tasks and the Projects as the Banda menu's sources say them. */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { MenuRow, WindowApi } from "@banda/ui/module"
import type { Listed, Lists } from "@banda/ui/pane"
import { expect, test, vi } from "vitest"
import "../registry"
import {
  nowRows,
  projectRows,
  projectsSource,
  type TasksAt,
  taskRows,
} from "./sources"

const task = (id: string, more: Partial<Listed> = {}) =>
  ({
    id,
    title: id,
    mark: "idle",
    changed: 0,
    pane: { kind: "agents.task", args: { thread: id } },
    ...more,
  }) as Listed

const actsOf = ({ acts = [] }: MenuRow) =>
  typeof acts === "function" ? acts() : acts

const s1 = "s1" as ProjectId
const banda = { id: s1, name: "banda", folder: "/b" } as ProjectSummary
const gone = {
  id: "s2",
  name: "old",
  folder: "/o",
  missing: true,
} as unknown as ProjectSummary

const rows = (lists: Record<string, Listed[]>, more: Partial<TasksAt> = {}) =>
  taskRows(lists as Lists, {
    projects: [banda],
    now: 10,
    ...more,
  })

/** What choosing it, or one of its acts, asks of the window. */
const asked = (one: { run?: (window: WindowApi) => void }) => {
  const run = vi.fn()
  one.run?.({ run } as unknown as WindowApi)
  return run.mock.calls[0]
}

test("the empty menu says what calls the Person, then what works, as the sidebar has them, a few of each; with neither, what changed last", () => {
  const counted = (
    turn: Listed[],
    working: Listed[] = [],
    rest: Listed[] = [],
    asks: ("missing" | "closed")[] = []
  ) => {
    const rowed = (stand: "turn" | "working" | "open") => (listed: Listed) => ({
      project: banda,
      listed,
      stand,
    })
    return nowRows(
      {
        projects: asks.map((asks) => ({ project: gone, asks })),
        turn: turn.map(rowed("turn")),
        working: working.map(rowed("working")),
        rest: rest.map(rowed("open")),
      },
      { projects: [banda], now: 10 }
    )
  }
  const many = (n: number, mark: Listed["mark"]) =>
    Array.from({ length: n }, (_, i) => task(`${mark}${i}`, { mark }))
  const now = counted(many(5, "asking"), many(4, "working"))
  expect(now.map((row) => [row.heading, row.title])).toEqual([
    ["Needs you", "asking0"],
    ["Needs you", "asking1"],
    ["Needs you", "asking2"],
    ["Needs you", "asking3"],
    ["Working", "working0"],
    ["Working", "working1"],
    ["Working", "working2"],
  ])
  expect(now.every((row) => row.usual)).toBe(true)
  // Those done leave first, and no one else changes place.
  const [d0, d1, d2, d3] = many(4, "done")
  const [a0, a1] = many(2, "asking")
  expect(counted([d0, a0, d1, d2, d3, a1]).map((row) => row.title)).toEqual([
    "done0",
    "asking0",
    "done1",
    "asking1",
  ])
  // A Project that waits stands first, as in the sidebar, and counts.
  const [away, shut, ...rest] = counted(
    many(4, "asking"),
    [],
    [],
    ["missing", "closed"]
  )
  expect([away, shut].map(({ title }) => title)).toEqual([
    "“old” is missing",
    "“old” did not open",
  ])
  expect(rest).toHaveLength(2)
  // Enter does its card's first act.
  expect(away.inside?.project).toBe("s2")
  expect(asked(shut)).toEqual(["file.outside", { file: "/o" }])
  expect(actsOf(shut).map((act) => act.title)).toEqual([
    "Open folder",
    "Remove…",
  ])
  // What changed last only while nothing calls and nothing works.
  const calm = many(5, "idle").map((one, i) => ({ ...one, changed: i }))
  expect(counted([], [], calm).map((row) => [row.heading, row.title])).toEqual([
    ["Recent Tasks", "idle4"],
    ["Recent Tasks", "idle3"],
    ["Recent Tasks", "idle2"],
  ])
  expect(counted([], many(1, "working"), calm)).toHaveLength(1)
})

test("in a Project, its Tasks alone, in that order", () => {
  const lists = {
    s1: [task("a", { changed: 1 }), task("b", { changed: 2 })],
    s2: [task("c")],
  }
  const there = rows(lists, { entered: s1 })
  expect(there.map((row) => row.id)).toEqual(["thread:s1:b", "thread:s1:a"])
  expect(there.some((row) => row.usual)).toBe(false)
})

test("a Task is found by what it was asked too", () => {
  expect(rows({ s1: [task("a", { said: "the button" })] })[0].words).toContain(
    "the button"
  )
})

test("Tab on a Task opens it, beside, puts it off or archives it", () => {
  const acts = (more: Partial<Listed> = {}, at: Partial<TasksAt> = {}) =>
    actsOf(rows({ s1: [task("t2", more)] }, at)[0])
  const titles = (more?: Partial<Listed>) => acts(more).map((act) => act.title)
  expect(titles()).toEqual([
    "Open",
    "Open beside",
    "Look inside",
    "Later…",
    "Side chat",
    "Archive thread",
  ])
  expect(titles({ archived: true }).at(-1)).toBe("Unarchive thread")
  // One its Person only reads (#4286).
  expect(titles({ manages: false })).toEqual(["Open", "Open beside"])
  // One that asks may be put off, not archived (ADR 0098, decision 11).
  const asks = [{ by: "q1" }] as unknown as Listed["asks"]
  expect(titles({ mark: "asking", asks })).toEqual([
    "Answer",
    "Open",
    "Open beside",
    "Later…",
    "Side chat",
  ])
  const wake = acts({ later: { at: 1, until: 20 } } as Partial<Listed>)[3]
  expect(wake.title).toBe("Wake now")
  // Its App's item action, run by its id.
  expect(asked(wake)).toEqual(["task.wake", { project: s1, item: "t2" }])
  const where = { project: s1, pane: task("t2").pane }
  const [open, beside] = acts()
  expect(asked(open)).toEqual(["pane.pick", where])
  expect(asked(beside)).toEqual(["pane.beside", where])
  // The new window on the desktop opens it in a window of its own.
  const own = acts({}, { windows: "window" })[1]
  expect(own.title).toBe("Open in a new window")
  expect(asked(own)).toEqual(["pane.pop-out", where])
})

test("Enter on a Task that asks looks into its Question; on any other it opens it", () => {
  const asks = [{ by: "q1" }] as unknown as Listed["asks"]
  const [asking, idle] = rows({
    s1: [task("a", { mark: "asking", asks }), task("b")],
  })
  expect(asking).toMatchObject({ inside: { label: "a" } })
  expect(asking.run).toBeUndefined()
  // Enter's key stands once in Tab's list, on what Enter does.
  expect(
    actsOf(asking)
      .map((act) => !!act.key)
      .slice(0, 2)
  ).toEqual([true, false])
  expect(idle.inside).toBeUndefined()
  expect(asked(idle)?.[0]).toBe("pane.pick")
  expect(actsOf(idle)[2]).toMatchObject({ inside: { label: "b" } })
})

test("a Project is gone into, or a new Task starts there", () => {
  const [row] = projectRows([banda])
  expect(row).toMatchObject({ id: "project:s1", inside: { project: s1 } })
  const [open, start] = actsOf(row)
  expect([open.title, start.title]).toEqual(["Open", "New Task here"])
  expect(open.inside).toBe(row.inside)
  expect(asked(start)).toEqual(["new.task@1", { project: s1 }])
})

test("one whose folder is missing says so, and offers nothing else", () => {
  const [row] = projectRows([gone])
  expect(row).toMatchObject({
    id: "project.locate.s2",
    aside: "Folder missing",
    verb: "Locate…",
  })
  expect(row.acts).toBeUndefined()
})

test("banda menu project.<name> names a Project by its name or ID", () => {
  const named = (route: string) =>
    projectsSource.route?.(route, [banda, gone])?.project
  expect(named("project.Banda")).toBe("s1")
  expect(named("project.s1")).toBe("s1")
  expect(named("project.locate.s2")).toBe("s2")
  expect(named("project.nope")).toBeUndefined()
  expect(named("banda")).toBeUndefined()
})
