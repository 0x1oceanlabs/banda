import type { PaneState } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { besideCopy, copyOf } from "./registry"

const task = (worksIn?: string): PaneState => ({
  kind: "agents.task",
  args: {
    thread: "t1",
    harness: "claude",
    title: "T",
    ...(worksIn && { worksIn }),
  },
})
const diff = (copy?: string): PaneState => ({
  kind: "git.diff",
  args: { scope: { kind: "changes" }, file: null, ...(copy && { copy }) },
})

test("a Pane's Copy is what its kind says, or the copy of its args", () => {
  expect(copyOf(task("quiet-3f2a"))).toBe("quiet-3f2a")
  expect(copyOf(task())).toBeNull()
  expect(copyOf(diff("c1"))).toBe("c1")
  expect(copyOf(diff())).toBeNull()
  // A draft's choice of a Copy is no Copy yet.
  expect(copyOf({ kind: "agents.task", args: { copy: true } })).toBeNull()
})

test("a Pane that acts in a folder takes the Copy of the Pane it opens beside", () => {
  expect(besideCopy(diff(), task("quiet-3f2a")).args).toMatchObject({
    copy: "quiet-3f2a",
  })
  // From another such Pane too, as a terminal beside a Diff in a Copy.
  const terminal: PaneState = { kind: "terminal.terminal", args: {} }
  expect(besideCopy(terminal, diff("c1")).args).toEqual({ copy: "c1" })
  // One that names its own keeps it; beside none, and a kind that acts in
  // no folder, it is as it was.
  expect(besideCopy(diff("c2"), task("c1")).args).toMatchObject({ copy: "c2" })
  expect(besideCopy(diff(), task())).toEqual(diff())
  expect(besideCopy(diff(), null)).toEqual(diff())
  const browser: PaneState = { kind: "browser.browser", args: {} }
  expect(besideCopy(browser, task("c1"))).toBe(browser)
  // Files names whole paths: it takes none yet.
  const files: PaneState = { kind: "files.tree", args: { dir: "" } }
  expect(besideCopy(files, task("c1"))).toBe(files)
})
