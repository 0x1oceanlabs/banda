import { expect, test } from "vitest"
import type { ProjectSummary } from "@banda/contract"
import { hearable, sameProjects } from "./projects"

const project: ProjectSummary = {
  id: "one",
  name: "Work",
  folder: "/work",
  pinned: false,
  archived: false,
  sees_others: false,
  sign: { kind: "letters", text: "W", picked: false },
  trusted: true,
  scratch: false,
  missing: false,
}

test("promotion changes a Project list even if no other field changes", () => {
  expect(sameProjects([{ ...project, scratch: true }], [project])).toBe(false)
})

test("a source alone can join, move or split a Project's group", () => {
  const first = { ...project, source: "one" }
  const next = { ...project, source: "two" }
  expect(sameProjects([project], [first])).toBe(false)
  expect(sameProjects([first], [next])).toBe(false)
  expect(sameProjects([next], [project])).toBe(false)
  expect(sameProjects([first], [{ ...first }])).toBe(true)
})

test("a change of trust changes a Project list, so its sign's corner follows", () => {
  expect(sameProjects([{ ...project, trusted: false }], [project])).toBe(false)
})

test("trust said changes a Project list, so its settings stop offering Trust…", () => {
  expect(sameProjects([{ ...project, trust_said: true }], [project])).toBe(
    false
  )
})

test("an Arc may hear its own machine's Projects, but one put away, with no folder or of one Task alone (#5769)", () => {
  const named = (id: string, more: Partial<ProjectSummary> = {}) => ({
    ...project,
    id,
    ...more,
  })
  const here = [
    named("a"),
    named("b", { archived: true }),
    named("c", { missing: true }),
    named("d", { scratch: true }),
    named("e"),
  ]
  const machines = [{ projects: [named("far")] }, { projects: here }]
  expect(hearable(machines, "e").map(({ id }) => id)).toEqual(["a", "e"])
  expect(hearable(undefined, "e")).toEqual([])
})
