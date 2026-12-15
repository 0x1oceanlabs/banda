import { PATHS } from "@banda/ui/lib/file-drag"
import { expect, test } from "vitest"
import { filesOf } from "./PageChooser"

const project = "p1"
/** Files of `project` are on the tab's machine; another's on the Mac. */
const across = (file: { project: string }) =>
  file.project === project ? undefined : "That file is on this Mac, not on arc"

/** A drop of Files' rows, each with its Project, as the page runs it. */
function rows(...files: { project: string; path: string }[]): DataTransfer {
  const data = new Map([[PATHS, JSON.stringify(files)]])
  return {
    files: [],
    types: [...data.keys()],
    getData: (type: string) => data.get(type) ?? "",
  } as unknown as DataTransfer
}

test("a page's chooser takes rows of Files of the tab's machine, as many as it takes (#3559)", () => {
  const one = { id: "c1", multiple: false }
  const notes = { project, path: "/srv/p1/notes.txt" }
  expect(filesOf(rows(notes), one, "arc", across)).toEqual([
    "/srv/p1/notes.txt",
  ])
  expect(filesOf(rows(notes, notes), one, "arc", across)).toEqual({
    why: "This page takes one file here.",
  })
  const many = { id: "c2", multiple: true }
  expect(filesOf(rows(notes, notes), many, "arc", across)).toHaveLength(2)
  expect(
    filesOf(rows({ project: "p2", path: "/a" }), many, "arc", across)
  ).toEqual({ why: "That file is on this Mac, not on arc" })
  expect(filesOf(rows(), many, "arc", across)).toEqual({
    why: "Only rows of Files on arc go to this page.",
  })
})
