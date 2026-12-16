import type { ProjectFile } from "@banda/core/react"
import { expect, test } from "vitest"
import { forPage } from "./PageChooser"

const project = "p1"
/** Files of `project` are on the tab's machine; another's on the Mac. */
const across = (file: { project: string }) =>
  file.project === project ? undefined : "That file is on this Mac, not on arc"

/** A drop of Files' rows, each with its Project, as it is read. */
const rows = (...files: { project: string; path: string }[]) =>
  files as ProjectFile[]

test("a page's chooser, or the page itself, takes rows of Files of the tab's machine and files of the Person's device, as many as it takes (#3559, #3610, #3678)", () => {
  const notes = { project, path: "/srv/p1/notes.txt" }
  const one = { why: "This page takes one file here." }
  expect(forPage(rows(notes), "arc", across, true)).toEqual({
    files: ["/srv/p1/notes.txt"],
  })
  expect(forPage(rows(notes, notes), "arc", across, true)).toEqual(one)
  expect(forPage(rows(notes, notes), "arc", across)).toEqual({
    files: ["/srv/p1/notes.txt", "/srv/p1/notes.txt"],
  })
  expect(forPage(rows({ project: "p2", path: "/a" }), "arc", across)).toEqual({
    why: "That file is on this Mac, not on arc",
  })
  for (const none of [rows(), null])
    expect(forPage(none, "arc", across)).toEqual({
      why: "This page takes files: from Files on arc, or from this device.",
    })

  const files = [new File(["a"], "a.png"), new File(["b"], "b.png")]
  const mine = { files, folder: false }
  expect(forPage(mine, "arc", across)).toEqual({ mine: files })
  expect(forPage(mine, "arc", across, true)).toEqual(one)
  expect(forPage({ files, folder: true }, "arc", across)).toEqual({
    why: "A page takes files: drop the files of the folder.",
  })
})
