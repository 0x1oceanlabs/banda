import type { ProjectId } from "@banda/contract"
import type { Item } from "@banda/contract/agents"
import type { Located } from "@banda/contract/files"
import { deviceFile, type PaneDevice, projectFile } from "@banda/core/react"
import { beforeEach, expect, test, vi } from "vitest"
import { wholeIn } from "./folder"
import { ThreadFiles, type FilesHands } from "./ThreadFiles"

const edited = vi.hoisted(() => [] as unknown[])
vi.mock("@banda/ui/lib/outside", () => ({
  openInEditor: (file: unknown, at: unknown) => {
    edited.push([file, at])
  },
}))

beforeEach(() => {
  edited.length = 0
})

const ARC = "arc-project" as ProjectId

const at = (file: string): Located & { line: number } => ({
  asked: file,
  file,
  relative: file,
  inside: true,
  line: 12,
})

/** A Thread's files through a fake engine, with what its Pane holds: a
 * device for which every file is this computer's, or none is. */
function filesOn(local: boolean, answer: Located[] = []) {
  const calls: unknown[][] = []
  const call = (...asked: unknown[]) => {
    calls.push(asked)
    return Promise.resolve(answer)
  }
  const files = new ThreadFiles({ call } as never, ARC)
  const ran: [string, unknown][] = []
  const device: PaneDevice = {
    has: () => true,
    local: (file) => (local ? deviceFile(file.path) : undefined),
    pathOf: () => undefined,
    across: () => undefined,
    machineOf: () => ({ engine: { call } as never, name: "arc" }),
  }
  const hands: FilesHands = {
    run: (action, args) => ran.push([action, args]),
    device,
    file: (path) => projectFile(ARC, path),
  }
  return { files, calls, ran, hands }
}

const tool = (title: string): Item =>
  ({ body: { kind: "tool", title, content: [] } }) as unknown as Item

test("the paths are asked of the Project's machine, with where its tools worked", async () => {
  const found = [at("/arc/w/src/a.ts")]
  const { files, calls, hands } = filesOn(false, found)
  files.follow([tool("Read /arc/w/src/a.ts")], hands)
  expect(await files.find(["src/a.ts"])).toBe(found)
  expect(calls).toEqual([
    [
      "files.locate",
      { paths: ["src/a.ts"], worked: ["/arc/w/src/a.ts"] },
      { project: ARC },
    ],
  ])
})

test("a changed file opens on its Project by the exact path in the Task's folder", () => {
  const { files, calls, ran, hands } = filesOn(false)
  files.follow([], hands)
  const path = "./notes/" + "a long folder/".repeat(12) + "100% done.md"
  const file = wholeIn("/arc/copy/", path)
  expect(file).toBe("/arc/copy/" + path.slice(2))
  expect(wholeIn(undefined, path)).toBeNull()
  expect(wholeIn("/arc/copy", "/other/notes.md")).toBe("/other/notes.md")
  expect(wholeIn(undefined, "C:\\work\\notes.md")).toBe("C:\\work\\notes.md")
  files.openPath(file!)
  expect(calls).toEqual([])
  expect(ran).toEqual([["show.file@1", { file, project: ARC, line: null }]])
})

test("a click opens the file at its line through the router", () => {
  const { files, ran, hands } = filesOn(false)
  files.follow([], hands)
  files.open(at("/arc/w/a.ts"), false)
  expect(ran).toEqual([
    ["show.file@1", { file: "/arc/w/a.ts", project: ARC, line: 12 }],
  ])
})

test("another machine's file opens in no editor here: Ctrl opens it in Files too, and the device's acts are not offered", () => {
  const { files, ran, hands } = filesOn(false)
  files.follow([], hands)
  files.open(at("/arc/w/a.ts"), true)
  files.edit(at("/arc/w/a.ts"))
  expect(edited).toEqual([])
  expect(ran).toEqual([
    ["show.file@1", { file: "/arc/w/a.ts", project: ARC, line: 12 }],
  ])
  expect(files.onDevice(at("/arc/w/a.ts"))).toBe(false)
})

test("this computer's file opens in the editor with Ctrl, as a DeviceFile", () => {
  const { files, ran, hands } = filesOn(true)
  files.follow([], hands)
  files.open(at("/home/me/a.ts"), true)
  expect(ran).toEqual([])
  expect(edited).toEqual([[deviceFile("/home/me/a.ts"), at("/home/me/a.ts")]])
  expect(files.onDevice(at("/home/me/a.ts"))).toBe(true)
})

test("with no device, a path has no way out of Banda", () => {
  const { files, hands } = filesOn(true)
  files.follow([], { run: hands.run })
  expect(files.onDevice(at("/w/a.ts"))).toBe(false)
})

test("in a tab at a door, this computer's file has no way out of Banda: Ctrl opens it in Files", () => {
  const { files, ran, hands } = filesOn(true)
  const runs = () => ({ runs: false as const, why: "app only" })
  files.follow([], { ...hands, runs })
  expect(files.onDevice(at("/home/me/a.ts"))).toBe(false)
  files.open(at("/home/me/a.ts"), true)
  expect(edited).toEqual([])
  expect(ran).toEqual([
    ["show.file@1", { file: "/home/me/a.ts", project: ARC, line: 12 }],
  ])
})
