import { afterEach, expect, test } from "vitest"
import { type Engine, type ProjectId, Refused } from "@banda/contract"
import type { Done } from "@banda/contract/files"
import { renameAll } from "./acts"
import { forgetAll, runSteps } from "./undo"

const work = "work" as ProjectId

/** An engine that answers each command by `answer`, and keeps what it
 * was asked, in order. */
function engineOf(answer: (method: string, params: unknown) => Done) {
  const asked: [string, unknown][] = []
  const engine = {
    command: async (method: string, params: unknown) => {
      asked.push([method, params])
      return answer(method, params)
    },
  } as unknown as Engine
  return { engine, asked }
}

const done = (more: Partial<Done> = {}): Done => ({
  paths: [],
  undo: [],
  ...more,
})

const RING = [
  { path: "/w/a", name: "b" },
  { path: "/w/b", name: "a" },
]

afterEach(forgetAll)

test("a bulk rename is one command, which its engine orders (P1-10)", async () => {
  const { engine, asked } = engineOf(() => done({ paths: ["/w/a", "/w/b"] }))
  expect(await renameAll({ engine, project: work }, RING)).toBe(true)
  expect(asked).toEqual([["files.rename_all", { renames: RING }]])
})

test("one that stops half-way says so, and is not all done", async () => {
  const { engine } = engineOf(() =>
    done({ paths: ["/w/b"], failed: "“a” is already in its folder." })
  )
  expect(await renameAll({ engine, project: work }, RING)).toBe(false)
})

test("an engine from before it is asked one rename at a time, a ring through one aside", async () => {
  const { engine, asked } = engineOf((method) => {
    if (method === "files.rename_all")
      throw new Refused({
        code: "invalid",
        message: "Files has no method rename_all.",
        unknown: "files.rename_all",
      })
    return done()
  })
  expect(await renameAll({ engine, project: work }, RING)).toBe(true)
  expect(asked.slice(1)).toEqual([
    ["files.rename", { path: "/w/a", name: ".a.banda-rename" }],
    ["files.rename", { path: "/w/b", name: "a" }],
    ["files.rename", { path: "/w/.a.banda-rename", name: "b" }],
  ])
})

test("its undo is one command, and one it cannot finish says why", async () => {
  const { engine, asked } = engineOf(() => done())
  const steps = [{ kind: "renames" as const, renames: RING }]
  await runSteps(engine, work, steps)
  expect(asked).toEqual([["files.rename_all", { renames: RING }]])
  const stops = engineOf(() => done({ failed: "“b” is there again." }))
  await expect(runSteps(stops.engine, work, steps)).rejects.toThrow(
    "“b” is there again."
  )
})
