/** The Tasks and the Projects as the Banda menu's sources say them. */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { MenuRow, WindowApi } from "@banda/ui/module"
import type { Listed, Lists } from "@banda/ui/pane"
import { expect, test, vi } from "vitest"
import "../registry"
import { projectRows, projectsSource, type TasksAt, taskRows } from "./sources"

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
    typed: false,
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

test("before a word is typed, six Tasks are offered: the Person's turn first, then what changed last", () => {
  const many = Array.from({ length: 8 }, (_, n) =>
    task(`t${n}`, { changed: n })
  )
  many[0].mark = "done"
  const usual = rows({ s1: many }).filter((row) => row.usual)
  expect(usual.map((row) => row.title)).toEqual([
    "t0",
    "t7",
    "t6",
    "t5",
    "t4",
    "t3",
  ])
  expect(new Set(usual.map((row) => row.heading))).toEqual(
    new Set(["Recent Tasks"])
  )
})

test("in a Project, its Tasks alone, in that order", () => {
  const lists = {
    s1: [task("a", { changed: 1 }), task("b", { changed: 2 })],
    s2: [task("c")],
  }
  const there = rows(lists, { entered: s1, typed: true })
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
    "Later…",
    "Side chat",
    "Archive thread",
  ])
  expect(titles({ archived: true }).at(-1)).toBe("Unarchive thread")
  // One its Person only reads (#4286).
  expect(titles({ manages: false })).toEqual(["Open", "Open beside"])
  // One that asks may be put off, not archived (ADR 0098, decision 11).
  expect(titles({ mark: "asking" })).toEqual([
    "Open",
    "Open beside",
    "Later…",
    "Side chat",
  ])
  const wake = acts({ later: { at: 1, until: 20 } } as Partial<Listed>)[2]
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
    aside: "Folder missing · Locate folder",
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
