import type { ProjectId } from "@banda/contract"
import type { Listed } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { grouped, ledOf, sinceOf } from "./led"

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
const started = (...all: Listed[]) =>
  all.map((listed) => ({ project: "p1" as ProjectId, listed }))
const names = (groups: ReturnType<typeof grouped>) =>
  groups.map(({ group, tasks }) => [
    group,
    ...tasks.map(({ listed }) => listed.id),
  ])

test("its Tasks stand in four groups, the latest first, and a group with none is not there", () => {
  const led = ledOf(
    started(
      task("open", { stands: { stand: "open" } }),
      task("put off", {
        stands: { stand: "later" },
        later: { at: NOW - 5_000, until: NOW + 86_400_000 },
      }),
      task("put away", { archived: true, stands: { stand: "archived" } }),
      task("done", { mark: "done", stands: { stand: "turn" } }),
      task("works", { mark: "working", stands: { stand: "working" } }),
      task("waits on", { stands: { stand: "waits_on" } }),
      task("failed", {
        mark: "failed",
        changed: NOW - 9_000,
        stands: { stand: "turn" },
      }),
      task("asks", { mark: "asking", stands: { stand: "turn" } })
    )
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

test("one put off counts from when it was, not from when it comes back", () => {
  const later = { at: NOW - 5_000, until: NOW + 86_400_000 }
  const listed = task("put off", { stands: { stand: "later" }, later })
  expect(sinceOf(listed, NOW)).toBe(later.at)
})
