import type { Engine, ProjectId, ProjectSummary } from "@banda/contract"
import { expect, test, vi } from "vitest"
import { arcNamed, arcsProject, draftsProject } from "./new-arc"

test("an Arc is named by the Project it hears, cut where an engine would not take it", () => {
  expect(arcNamed({ name: "banda" })).toBe("banda arc")
  const long = arcNamed({ name: "я".repeat(300) })
  expect([...long]).toHaveLength(120)
  expect(long.endsWith(" arc")).toBe(true)
})

test("the first Arc lives in the Project Arc: one listed is taken, else one is made, trusted, by the draft's one command (#3892)", async () => {
  const command = vi.fn(() => Promise.resolve({ id: "made" }))
  const engine = { command } as unknown as Engine
  const project = (more: Partial<ProjectSummary>) =>
    ({ id: "p1", name: "Arc", ...more }) as ProjectSummary
  expect(await arcsProject(engine, [project({})], "c1")).toBe("p1")
  expect(command).not.toHaveBeenCalled()
  // A scratch Project, or one whose folder is missing, is no place for it.
  const others = [
    project({ id: "s" as ProjectId, scratch: true }),
    project({ id: "m" as ProjectId, missing: true }),
    project({ id: "w" as ProjectId, name: "Work" }),
  ]
  expect(await arcsProject(engine, others, "c1")).toBe("made")
  expect(command).toHaveBeenCalledWith(
    "projects.create",
    { name: "Arc", trusted: true },
    undefined,
    "c1"
  )
})

test("a draft that is no first Arc's makes a scratch Project by its command (ADR 0046)", async () => {
  const command = vi.fn(() => Promise.resolve({ id: "s1" }))
  const engine = { command } as unknown as Engine
  expect(await draftsProject(engine, "c2")).toBe("s1")
  expect(command).toHaveBeenCalledWith(
    "projects.create",
    { scratch: true },
    undefined,
    "c2"
  )
})
