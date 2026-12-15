import type { ProjectId } from "@banda/contract"
import type { WindowApi } from "@banda/ui/module"
import { expect, test, vi } from "vitest"
import { tablesThrough } from "./look"
import { showTable } from "./TablePane"

const R1 = "r1" as ProjectId

function windowOf() {
  const [open, peek] = [vi.fn(), vi.fn()]
  return { window: { open, peek } as unknown as WindowApi, open, peek }
}

test("a reply's table is looked at in Quick Look, and kept as a Pane only when asked (ADR 0193, decision 2)", () => {
  const looked = windowOf()
  showTable.run(looked.window, { thread: "t", entry: "e", nth: 1, project: R1 })
  expect(looked.open).not.toHaveBeenCalled()
  expect(looked.peek).toHaveBeenCalledWith(
    expect.objectContaining({
      kind: "agents.table",
      args: { thread: "t", entry: "e", nth: 1 },
    }),
    R1,
    { whole: false }
  )

  const kept = windowOf()
  showTable.run(kept.window, {
    thread: "t",
    entry: "e",
    nth: 0,
    project: R1,
    keep: true,
  })
  expect(kept.peek).not.toHaveBeenCalled()
  expect(kept.open).toHaveBeenCalledWith(
    expect.objectContaining({
      kind: "agents.table",
      args: { thread: "t", entry: "e", nth: 0 },
    }),
    R1,
    { again: false }
  )
})

test("a table with no Task, message or place among the message's opens nothing", () => {
  const none = windowOf()
  showTable.run(none.window, { entry: "e", nth: 0 })
  showTable.run(none.window, { thread: "t", nth: 0 })
  showTable.run(none.window, { thread: "t", entry: "e" })
  showTable.run(none.window, { thread: "t", entry: "e", nth: -1 })
  showTable.run(none.window, { thread: "t", entry: "e", nth: 1.5 })
  expect(none.peek).not.toHaveBeenCalled()
  expect(none.open).not.toHaveBeenCalled()
})

test("a Thread looks at its tables through the action, as an Agent or the CLI would (window rule 3)", () => {
  const run = vi.fn()
  const look = tablesThrough(run, R1)!
  look({ thread: "t", entry: "e", nth: 2 })
  look({ thread: "t", entry: "e", nth: 0 }, true)
  expect(run.mock.calls).toEqual([
    [
      "agents.table.show",
      { thread: "t", entry: "e", nth: 2, project: R1, whole: true },
    ],
    [
      "agents.table.show",
      { thread: "t", entry: "e", nth: 0, project: R1, keep: true },
    ],
  ])
  expect(tablesThrough(undefined, R1)).toBeNull()
})

test("a chat's table is looked at over the whole window, as its host asks (#3671)", () => {
  const whole = windowOf()
  showTable.run(whole.window, {
    thread: "t",
    entry: "e",
    nth: 1,
    project: R1,
    whole: true,
  })
  expect(whole.peek).toHaveBeenCalledWith(
    expect.objectContaining({ kind: "agents.table" }),
    R1,
    { whole: true }
  )
})
