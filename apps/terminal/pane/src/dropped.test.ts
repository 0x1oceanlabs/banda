import type { ProjectId } from "@banda/contract"
import {
  deviceFile,
  type PaneDevice,
  projectFile,
  type ProjectFile,
} from "@banda/core/react"
import { PATHS } from "@banda/ui/lib/file-drag"
import { expect, test } from "vitest"
import { droppedOn, quoted, typedOf } from "./dropped"

const ARC = "arc" as ProjectId
const MAC = "mac" as ProjectId

/** A drop of Files' rows, or of another app's files at `paths`. */
function drop(rows: ProjectFile[], files: string[] = []): DataTransfer {
  return {
    types: rows.length ? [PATHS] : files.length ? ["Files"] : ["text/plain"],
    getData: (type: string) => (type === PATHS ? JSON.stringify(rows) : ""),
    files: files.map((path) => ({ name: path, path })),
  } as unknown as DataTransfer
}

/** The device of a window on `here`, whose desktop reads a dropped
 * file's path or not. */
function at(
  here: ProjectId,
  reads = true
): { device: PaneDevice; file: (path: string) => ProjectFile } {
  const device: PaneDevice = {
    has: () => true,
    local: (one) => (one.project === here ? deviceFile(one.path) : undefined),
    pathOf: (one) =>
      reads ? deviceFile((one as unknown as { path: string }).path) : undefined,
    across: (one, to) =>
      one.project === to ? undefined : `That file is on ${one.project}`,
    machineOf: () => ({ engine: {} as never, name: here }),
  }
  return { device, file: (path) => projectFile(ARC, path) }
}

test("Files' rows of the terminal's machine type their paths", () => {
  const rows = [projectFile(ARC, "/home/r/a b.txt"), projectFile(ARC, "/x")]
  expect(droppedOn(drop(rows), ARC, at(MAC))).toEqual({
    paths: ["/home/r/a b.txt", "/x"],
  })
  expect(droppedOn(drop([projectFile(MAC, "/y")]), ARC, at(MAC))).toEqual({
    why: "That file is on mac",
  })
})

test("another app's files type their paths in a terminal on this computer, and are kept on its machine first in another", () => {
  expect(droppedOn(drop([], ["/home/r/shot.png"]), ARC, at(ARC))).toEqual({
    paths: ["/home/r/shot.png"],
  })
  const shot = drop([], ["/home/r/shot.png"])
  expect(droppedOn(shot, ARC, at(MAC))).toEqual({ keep: [...shot.files] })
  // A tab's file has no path on this computer.
  const tabs = drop([], ["/a"])
  expect(droppedOn(tabs, ARC, at(ARC, false))).toEqual({
    keep: [...tabs.files],
  })
  expect(droppedOn(drop([]), ARC, at(ARC))).toBeNull()
})

test("a drop of a file with a path here and one without types the first's own path and keeps only the second, in their order (#4622)", () => {
  const files = [
    { name: "shot.png", path: "/home/r/shot.png" },
    { name: "made.txt" },
  ]
  const mixed = {
    types: ["Files"],
    getData: () => "",
    files,
  } as unknown as DataTransfer
  const device: PaneDevice = {
    ...at(ARC).device,
    pathOf: (one) => {
      const path = (one as unknown as { path?: string }).path
      return path === undefined ? undefined : deviceFile(path)
    },
  }
  const file = (path: string) => projectFile(ARC, path)
  expect(droppedOn(mixed, ARC, { device, file })).toEqual({
    keep: ["/home/r/shot.png", files[1]],
  })
})

test("a path is quoted for a shell only where it must be", () => {
  expect(quoted("/home/r/src/main.rs")).toBe("/home/r/src/main.rs")
  expect(quoted("/home/r/My Files/it's.txt")).toBe(
    "'/home/r/My Files/it'\\''s.txt'"
  )
  expect(quoted("/tmp/$HOME;rm")).toBe("'/tmp/$HOME;rm'")
  expect(quoted("C:\\Users\\r\\it's here.txt")).toBe(
    '"C:\\Users\\r\\it\'s here.txt"'
  )
  expect(quoted("\\\\arc\\share\\a b")).toBe('"\\\\arc\\share\\a b"')
  expect(typedOf(["/a", "/b c"])).toBe("/a '/b c' ")
})
