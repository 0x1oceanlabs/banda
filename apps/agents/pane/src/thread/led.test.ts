import type { Listed, Lists } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { grouped, ledBy } from "./led"

const NOW = 1_000_000
const task = (id: string, more: Partial<Listed>): Listed => ({
  id,
  title: id,
  mark: "rest",
  changed: NOW - 1_000,
  parent: "arc",
  pane: { kind: "agents.task", args: { thread: id } },
  ...more,
})
const lists = (all: Record<string, Listed[]>) => all as unknown as Lists
const names = (groups: ReturnType<typeof grouped>) =>
  groups.map(({ group, tasks }) => [
    group,
    ...tasks.map(({ listed }) => listed.id),
  ])

test("an Arc leads the Tasks its Agent started, of every Project, but one archived and what another App lists of one", () => {
  const led = ledBy(
    lists({
      p1: [
        task("mine", {}),
        task("another's", { parent: "other" }),
        task("the Person's", { parent: undefined }),
        task("put away", { archived: true }),
        task("its browser", { on: "agent" }),
      ],
      p2: [task("elsewhere", {})],
    }),
    "arc"
  )
  expect(led.map(({ project, listed }) => [project, listed.id])).toEqual([
    ["p1", "mine"],
    ["p2", "elsewhere"],
  ])
})

test("its Tasks stand in four groups, the latest first, and a group with none is not there", () => {
  const led = ledBy(
    lists({
      p1: [
        task("open", { stands: { stand: "open" } }),
        task("put off", { stands: { stand: "later" } }),
        task("done", { mark: "done", stands: { stand: "turn" } }),
        task("works", { mark: "working", stands: { stand: "working" } }),
        task("waits on", { stands: { stand: "waits_on" } }),
        task("failed", {
          mark: "failed",
          changed: NOW - 9_000,
          stands: { stand: "turn" },
        }),
        task("asks", { mark: "asking", stands: { stand: "turn" } }),
      ],
    }),
    "arc"
  )
  expect(names(grouped(led, NOW))).toEqual([
    ["Waiting on you", "asks", "failed"],
    ["Working", "works", "waits on"],
    ["Done", "done"],
    ["Open", "open", "put off"],
  ])
  expect(names(grouped(led.slice(0, 1), NOW))).toEqual([["Open", "open"]])
  expect(grouped([], NOW)).toEqual([])
})
