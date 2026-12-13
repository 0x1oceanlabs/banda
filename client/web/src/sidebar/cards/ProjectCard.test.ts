import { expect, test } from "vitest"
import type { ProjectSummary } from "@banda/contract"
import { projectSays } from "./ProjectCard"

const project: ProjectSummary = {
  id: "p1",
  name: "banda",
  folder: "/home/roma/code/banda",
  pinned: false,
  archived: false,
  sees_others: false,
  sign: { kind: "letters", text: "b", picked: false },
  trusted: true,
  scratch: false,
  missing: true,
}

test("one that did not open says the engine's words as they are, and offers its folder, not Locate (#2820)", () => {
  const closed = {
    ...project,
    closed: "This Project is open in another Banda.",
  }
  expect(projectSays({ project: closed, asks: "closed" })).toEqual({
    title: "“banda” did not open",
    why: "This Project is open in another Banda.",
    acts: ["Open folder", "Remove…"],
  })
  expect(projectSays({ project, asks: "missing" }).acts).toEqual([
    "Locate…",
    "Remove…",
  ])
})
