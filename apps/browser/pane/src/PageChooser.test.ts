import type { ProjectFile } from "@banda/core/react"
import { expect, test } from "vitest"
import { filesOf } from "./PageChooser"

const project = "p1"
/** Files of `project` are on the tab's machine; another's on the Mac. */
const across = (file: { project: string }) =>
  file.project === project ? undefined : "That file is on this Mac, not on arc"

/** A drop of Files' rows, each with its Project, as it is read. */
const rows = (...files: { project: string; path: string }[]) =>
  files as ProjectFile[]

test("a page's chooser, or the page itself, takes rows of Files of the tab's machine, as many as it takes (#3559, #3610)", () => {
  const notes = { project, path: "/srv/p1/notes.txt" }
  expect(filesOf(rows(notes), "arc", across, true)).toEqual([
    "/srv/p1/notes.txt",
  ])
  expect(filesOf(rows(notes, notes), "arc", across, true)).toEqual({
    why: "This page takes one file here.",
  })
  expect(filesOf(rows(notes, notes), "arc", across)).toHaveLength(2)
  expect(filesOf(rows({ project: "p2", path: "/a" }), "arc", across)).toEqual({
    why: "That file is on this Mac, not on arc",
  })
  for (const none of [rows(), null])
    expect(filesOf(none, "arc", across)).toEqual({
      why: "Only rows of Files on arc go to this page.",
    })
})
