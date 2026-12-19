import type { ProjectSummary } from "@banda/contract"
import { expect, test } from "vitest"
import { entriesOf } from "./ProjectMenu"

const project = (id: string): ProjectSummary => ({
  id,
  name: id,
  folder: `/${id}`,
  pinned: false,
  archived: false,
  sees_others: false,
  sign: { kind: "letters", text: id[0]!, picked: false },
  trusted: true,
  scratch: false,
  missing: false,
})
const banda = project("banda")

test("a Project's menu: Open folder, Project settings…; then Remove from Banda…; no New Thread here and no Archive its Tasks (ADR 0098, decision 16, as Roma amended it on 2026-11-12 and 2026-12-19)", () => {
  expect(entriesOf(banda)).toEqual([["folder", "settings"], ["remove"]])
})

test("a missing folder is located first; trust is asked over a Task's composer, not here (#4008)", () => {
  const gone = { ...banda, missing: true }
  expect(entriesOf(gone)).toEqual([
    ["locate", "folder", "settings"],
    ["remove"],
  ])
  // One that did not open has its folder: nothing to locate (#2820).
  const closed = { ...gone, closed: "This Project is open in another Banda." }
  expect(entriesOf(closed)).toEqual([["folder", "settings"], ["remove"]])
})
