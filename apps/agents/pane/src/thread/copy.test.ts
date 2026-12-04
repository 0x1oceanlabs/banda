import type { ThreadId } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { turnDiffPane } from "./session"

const THREAD = "01a23970-30b0-766a-a733-ca67de6adedb" as ThreadId

test("the Diff a Task in a Copy opens shows the Copy, and any other the Project's folder", () => {
  const beside = turnDiffPane(THREAD, "t1", "a.txt", "quiet-sounds-3f2a")
  expect(beside.kind).toBe("git.diff")
  expect(beside.args).toMatchObject({
    copy: "quiet-sounds-3f2a",
    file: "a.txt",
  })
  expect(turnDiffPane(THREAD, "t1").args).not.toHaveProperty("copy")
})
