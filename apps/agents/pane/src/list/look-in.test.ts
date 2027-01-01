/** What the Banda menu looks into of a Task that asks nothing. */
import type { ProjectId } from "@banda/contract"
import type { TurnView } from "@banda/contract/agents"
import { dayAt, MINUTE } from "@banda/ui/lib/words"
import type { WindowApi } from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import { beforeEach, expect, test, vi } from "vitest"
import { type Doing, inRows, keptUnsent, looksIn, standsIn } from "./look-in"

const project = "p1" as ProjectId
const now = new Date(2026, 11, 31, 18, 30).getTime()
const task = (more: Partial<Listed> = {}) =>
  ({
    id: "t1",
    title: "Banda UI",
    mark: "working",
    changed: now,
    began: now - 2 * MINUTE,
    pane: { kind: "agents.task", args: {} },
    ...more,
  }) as Listed
const turn = (id: string, state: string, can: object) =>
  ({ id, state, can }) as unknown as TurnView

const doing = {
  send: vi.fn<Doing["send"]>(async () => {}),
  retry: vi.fn<Doing["retry"]>(async () => {}),
  stop: vi.fn<Doing["stop"]>(async () => {}),
}
beforeEach(() => vi.clearAllMocks())
const rows = (item: Listed, turns: TurnView[] | undefined, words = "") =>
  inRows(item, turns, words, now, project, doing)
const titles = (all: { title: string }[]) => all.map(({ title }) => title)

test("a Task is looked into beside opening it, unless it is put away, out of reach or only read", () => {
  expect(looksIn(task(), project)).toMatchObject({
    title: "Look inside",
    beside: true,
    inside: { id: "agents.in.t1", label: "Banda UI", on: project },
  })
  for (const more of [{ archived: true }, { away: true }, { manages: false }])
    expect(looksIn(task(more as Partial<Listed>), project)).toBeUndefined()
})

test("it says how the Task stands, since when, and what its Agent does", () => {
  expect(standsIn(task(), now)).toBe("Working for 2m")
  expect(standsIn(task({ began: now }), now)).toBe("Working")
  const reads = { what: "read", title: "ADR 0017" } as Listed["doing"]
  expect(standsIn(task({ doing: reads }), now)).toBe(
    "Working for 2m · Reads ADR 0017"
  )
  const failed = task({ mark: "failed", changed: now - 5 * MINUTE })
  expect(standsIn(failed, now)).toBe("Failed · 5m")
  const asleep = (later: object) =>
    task({ mark: "rest", later: { at: now, ...later } as Listed["later"] })
  expect(standsIn(asleep({ until: now + 5 * MINUTE }), now)).toBe(
    "Later, until 18:35"
  )
  expect(standsIn(asleep({ someday: true }), now)).toBe("Later")
})

test("the way there is first; Stop takes the turn that runs, before one that waits", async () => {
  expect(titles(rows(task(), undefined))).toEqual(["Open the Task"])
  const all = rows(task(), [
    turn("runs", "running", { stop: true }),
    turn("waits", "queued", { stop: true }),
  ])
  expect(titles(all)).toEqual([
    "Open the Task",
    "Stop",
    "Put off until tomorrow",
  ])
  expect(await all[1]!.here?.()).toEqual({ did: "Stopped", back: true })
  expect(doing.stop).toHaveBeenCalledExactlyOnceWith("runs")
  const run = vi.fn()
  all[2]!.run?.({ run } as unknown as WindowApi)
  expect(run).toHaveBeenCalledExactlyOnceWith("task.later", {
    project,
    item: "t1",
    until: dayAt(now, 1, 9, 0),
  })
})

test("a failed turn is tried again as its engine lets it; one that sleeps is not put off", async () => {
  const later = { at: now, until: now + MINUTE } as Listed["later"]
  const all = rows(task({ mark: "failed", later }), [
    turn("cut", "failed", { retry: true }),
  ])
  expect(titles(all)).toEqual(["Open the Task", "Try again"])
  await all[1]!.here?.()
  expect(doing.retry).toHaveBeenCalledExactlyOnceWith("cut")
})

test("words typed are sent to it, and nothing else is offered with them", async () => {
  const [row, ...rest] = rows(task(), [], "2 more pictures")
  expect([row!.title, row!.verb, rest]).toEqual([
    "“2 more pictures”",
    "Send",
    [],
  ])
  expect(await row!.here?.()).toEqual({ did: "Sent to Banda UI", back: true })
  expect(doing.send).toHaveBeenCalledExactlyOnceWith("2 more pictures")
})

test("words refused once the Person left are kept; before that the field has them", async () => {
  const keep = vi.fn()
  const refused = () => Promise.reject(new Error("refused"))
  await expect(keptUnsent(refused(), () => true, keep)).rejects.toThrow()
  expect(keep).not.toHaveBeenCalled()
  await expect(keptUnsent(refused(), () => false, keep)).rejects.toThrow()
  expect(keep).toHaveBeenCalledOnce()
  await keptUnsent(Promise.resolve(), () => false, keep)
  expect(keep).toHaveBeenCalledOnce()
})
