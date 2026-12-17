import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { expect, test, vi } from "vitest"
import type { Entry, Workspaces } from "../tiling/model"

vi.mock("../registry", () => ({
  runningOf: ({ args }: PaneState) => args.runs ?? [],
}))

const { leavesRunning } = await import("./let-go")

const A = "a" as ProjectId
const B = "b" as ProjectId

const entry = (project: ProjectId, kind: string, args = {}): Entry =>
  ({ id: "e1", project, pane: { kind, args } }) as Entry

/** Workspaces that show `shown` alone. */
const showing = (...shown: Entry[]) =>
  ({
    current: 0,
    list: [{ focus: 0, columns: [{ active: 0, entries: shown }] }],
  }) as unknown as Workspaces

test("a Pane that left leaves running what it kept on its machine and no Pane shows any more (#3765, #3936)", () => {
  const one = entry(A, "terminal.terminal", { runs: ["1"] })
  expect(leavesRunning(one, showing())).toBe(true)
  // A place given another shell left the first one running.
  const other = entry(A, "terminal.terminal", { runs: ["2"] })
  expect(leavesRunning(one, showing(other))).toBe(true)
  // Its title or its address changed, or another Pane shows it too.
  const titled = { ...one, pane: { ...one.pane, args: { runs: ["1"], t: 1 } } }
  expect(leavesRunning(one, showing(titled))).toBe(false)
  expect(leavesRunning(one, showing(other, { ...one, id: "e2" }))).toBe(false)
  // Another machine's, or another kind's, has its own of that ID.
  expect(leavesRunning(one, showing({ ...one, project: B }))).toBe(true)
  const tab = entry(A, "browser.browser", { runs: ["1"] })
  expect(leavesRunning(one, showing(tab))).toBe(true)
  // One of two tabs went.
  const both = entry(A, "browser.browser", { runs: ["1", "2"] })
  expect(leavesRunning(both, showing(tab))).toBe(true)
  expect(leavesRunning(tab, showing(both))).toBe(false)
  // A file's Pane, a new Task's empty tile, a terminal with no shell yet.
  expect(leavesRunning(entry(A, "files.file"), showing())).toBe(false)
})
