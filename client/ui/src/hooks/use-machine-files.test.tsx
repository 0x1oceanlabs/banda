// @vitest-environment happy-dom
import type { Engine } from "@banda/contract"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, test } from "vitest"
import { type MachineFiles, useMachineFiles } from "./use-machine-files"

const flags = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
let root: Root
beforeEach(() => {
  flags.IS_REACT_ACT_ENVIRONMENT = true
  root = createRoot(document.createElement("div"))
})
afterEach(() => act(() => root.unmount()))

/** A machine's engine: it says each of its files as it is, as a window
 * begins to follow them, then each it is told `changed`; a read waits for
 * the test to answer it, in the order it picks. */
function machine(...has: string[]) {
  let told: ((piece: { file: string }) => void) | undefined
  const reads: {
    file: string
    done: (answer: object) => void
    fail: (error: Error) => void
  }[] = []
  const engine = {
    call: (method: string, { file }: { file: string }) => {
      expect(method).toBe("keys.settings_read")
      return new Promise((done, fail) => reads.push({ file, done, fail }))
    },
    stream: (
      _project: unknown,
      method: string,
      _params: unknown,
      piece: (said: { file: string }) => void
    ) => {
      expect(method).toBe("keys.settings_changed")
      told = piece
      for (const file of has) piece({ file })
      return () => (told = undefined)
    },
  } as unknown as Engine
  return {
    engine,
    reads,
    changed: (file: string) => act(async () => told?.({ file })),
    /** Answers the read numbered `at` with the file's `rev`. */
    answer: (at: number, rev: string) =>
      act(async () => reads[at]!.done({ file: reads[at]!.file, rev })),
    away: (at: number) =>
      act(async () => reads[at]!.fail(new Error("arc is away"))),
    following: () => told !== undefined,
  }
}

let seen: MachineFiles = {}
const show = (files: MachineFiles) => {
  seen = files
}
function Probe({ engine, files }: { engine?: Engine; files: string[] }) {
  show(useMachineFiles(engine, files))
  return null
}
const draw = (engine: Engine | undefined, ...files: string[]) =>
  act(async () => root.render(<Probe engine={engine} files={files} />))
/** Each file the hook says, by its `rev`. */
const revs = () =>
  Object.fromEntries(Object.values(seen).map(({ file, rev }) => [file, rev]))

test("each file asked for is read as its machine says it first, and again as it changes; no other is", async () => {
  const arc = machine("agents.toml", "browser.toml", "files.toml")
  await draw(arc.engine, "browser.toml", "files.toml")
  expect(seen).toEqual({})
  await arc.answer(0, "b1")
  expect(revs()).toEqual({ "browser.toml": "b1" })
  await arc.answer(1, "f1")
  await arc.changed("agents.toml")
  await arc.changed("browser.toml")
  expect(arc.reads.map(({ file }) => file)).toEqual([
    "browser.toml",
    "files.toml",
    "browser.toml",
  ])
  // What it was stays till the new answer.
  expect(revs()).toEqual({ "browser.toml": "b1", "files.toml": "f1" })
  await arc.answer(2, "b2")
  expect(revs()).toEqual({ "browser.toml": "b2", "files.toml": "f1" })
})

test("of two reads of a file the newer alone counts, however they answer", async () => {
  const arc = machine("files.toml")
  await draw(arc.engine, "files.toml")
  await arc.changed("files.toml")
  await arc.answer(1, "new")
  await arc.answer(0, "old")
  expect(revs()).toEqual({ "files.toml": "new" })
})

test("other files asked of the same machine start with nothing, and one asked for again is read again", async () => {
  const arc = machine("browser.toml", "files.toml")
  await draw(arc.engine, "files.toml")
  await arc.answer(0, "f1")
  await draw(arc.engine, "browser.toml")
  expect(seen).toEqual({})
  await arc.answer(1, "b1")
  expect(revs()).toEqual({ "browser.toml": "b1" })
  await draw(arc.engine, "files.toml")
  expect(seen).toEqual({})
  await arc.answer(2, "f2")
  expect(revs()).toEqual({ "files.toml": "f2" })
})

test("a read that failed takes nothing from an older one still on its way", async () => {
  const arc = machine("files.toml")
  await draw(arc.engine, "files.toml")
  await arc.changed("files.toml")
  await arc.away(1)
  await arc.answer(0, "f1")
  expect(revs()).toEqual({ "files.toml": "f1" })
})

test("a file stays as it was last while its machine is away", async () => {
  const arc = machine("files.toml")
  await draw(arc.engine, "files.toml")
  await arc.answer(0, "f1")
  await arc.changed("files.toml")
  await arc.away(1)
  expect(revs()).toEqual({ "files.toml": "f1" })
})

test("another machine starts with nothing, and the one let go is heard no more; no machine, nothing", async () => {
  const arc = machine("files.toml")
  const mac = machine("files.toml")
  await draw(arc.engine, "files.toml")
  await arc.answer(0, "arc's")
  await arc.changed("files.toml")
  await draw(mac.engine, "files.toml")
  expect(seen).toEqual({})
  expect(arc.following()).toBe(false)
  await mac.answer(0, "mac's")
  // An answer asked for before it was let go.
  await arc.answer(1, "late")
  expect(revs()).toEqual({ "files.toml": "mac's" })
  await draw(undefined, "files.toml")
  expect(seen).toEqual({})
})
