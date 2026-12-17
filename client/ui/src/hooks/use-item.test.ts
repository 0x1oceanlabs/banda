import type { Listed, Lists } from "../pane"
import { expect, test } from "vitest"
import { startedBy } from "./use-item"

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
