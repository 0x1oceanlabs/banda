import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { expect, test, vi } from "vitest"
import type { Entry, Workspaces } from "../tiling/model"

vi.mock("../registry", () => ({
  showsOf: ({ args }: PaneState) => args.terminal ?? null,
}))

const { stands } = await import("./let-go")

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

test("a Pane shown in its place with other args closed nothing, unless it left the thing it showed (#3765)", () => {
  const tab = entry(A, "browser.browser", { to: "/" })
  const next = entry(A, "browser.browser", { to: "/next" })
  expect(stands(tab, showing(next))).toBe(true)
  // It closed, or its place is another Pane's, Project's or kind's now.
  expect(stands(tab, showing())).toBe(false)
  expect(stands(tab, showing({ ...next, id: "e2" }))).toBe(false)
  expect(stands(tab, showing(entry(B, "browser.browser")))).toBe(false)
  expect(stands(tab, showing(entry(A, "agents.task")))).toBe(false)
  // A terminal says its ID as it opens, and its title as that changes.
  const opening = entry(A, "terminal.terminal", { terminal: null })
  const shell = entry(A, "terminal.terminal", { terminal: "t1" })
  const other = entry(A, "terminal.terminal", { terminal: "t2" })
  expect(stands(opening, showing(shell))).toBe(true)
  const titled = entry(A, "terminal.terminal", { terminal: "t1", title: "vi" })
  expect(stands(shell, showing(titled))).toBe(true)
  // A place given another shell left the first one running.
  expect(stands(shell, showing(other))).toBe(false)
})
