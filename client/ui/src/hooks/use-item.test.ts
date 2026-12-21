import type { Listed, Lists } from "../pane"
import { expect, test } from "vitest"
import { startedBy, titleElsewhere } from "./use-item"

const task = (id: string, more: Partial<Listed> = {}): Listed => ({
  id,
  title: id,
  mark: "rest",
  changed: 1,
  pane: { kind: "agents.task", args: { thread: id } },
  ...more,
})
const lists = (all: Record<string, Listed[]>) => all as unknown as Lists

test("what a Thread's Agent started is found in every Project, but not what another App lists on one; none before the Thread itself is listed", () => {
  const all = {
    p1: [
      task("lead"),
      task("mine", { parent: "lead" }),
      task("another's", { parent: "other" }),
      task("its browser", { parent: "lead", on: "agent" }),
    ],
    p2: [task("elsewhere", { parent: "lead" })],
  }
  expect(
    startedBy(lists(all), "lead")?.map(({ project, listed }) => [
      project,
      listed.id,
    ])
  ).toEqual([
    ["p1", "mine"],
    ["p2", "elsewhere"],
  ])
  expect(startedBy(lists(all), "mine")).toEqual([])
  expect(startedBy(lists({ p2: all.p2 }), "lead")).toBeUndefined()
})

test("the title of another machine's Task is found by its ID, in whichever Project lists it; not of one of the machine that asks, nor of what another App lists on one, nor of what is archived or no Task", () => {
  const all = lists({
    p1: [
      task("t1", { on: "agent", title: "its browser", host: "boxb" }),
      task("shell", { task: false, host: "boxb" }),
      task("t3"),
      task("archived", { archived: true, host: "boxb" }),
    ],
    p2: [task("t1", { title: "The docs", host: "boxb", away: true })],
  })
  expect(titleElsewhere(all, "t1", undefined)).toBe("The docs")
  for (const none of ["shell", "t3", "archived", "gone"])
    expect(titleElsewhere(all, none, undefined)).toBeUndefined()
  // As a Pane of boxb reads it: its own Tasks are not elsewhere, and this
  // machine's are.
  expect(titleElsewhere(all, "t1", "boxb")).toBeUndefined()
  expect(titleElsewhere(all, "t3", "boxb")).toBe("t3")
})
