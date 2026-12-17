import type { ProjectId } from "@banda/contract"
import { toast } from "@banda/ui/components/sonner"
import type { WindowApi } from "@banda/ui/module"
import { afterEach, expect, test, vi } from "vitest"
import { showFile } from "./FilePane"

const R1 = "r1" as ProjectId

afterEach(() => vi.restoreAllMocks())

/** A window whose Project's machine answers `files.stat` with `stat`. */
function windowOf(stat: () => Promise<unknown[]>) {
  const call = vi.fn(async (method: string) =>
    method === "projects.copies" ? [] : stat()
  )
  const engine = { call, in: () => engine }
  const sessionOf = vi.fn(() => engine)
  const [open, peek] = [vi.fn(), vi.fn()]
  const window = {
    here: { get: () => ({ project: R1 }) },
    sessionOf,
    open,
    peek,
  } as unknown as WindowApi
  return { window, call, sessionOf, open, peek }
}

test("a file is shown once its Project's machine says it is there: at its line, or in Quick Look (ADR 0157; ADR 0106, law 1)", async () => {
  const there = windowOf(async () => [{ path: "/r1/a.ts" }])
  showFile(there.window, { file: "/r1/a.ts", line: 3 })
  await vi.waitFor(() => expect(there.open).toHaveBeenCalled())
  expect(there.call).toHaveBeenCalledWith(
    "files.stat",
    { paths: ["/r1/a.ts"] },
    { project: R1, once: true }
  )
  expect(there.open.mock.calls[0]![0]).toMatchObject({
    kind: "files.file",
    args: { path: "/r1/a.ts", line: 3 },
  })
  expect(there.open.mock.calls[0]![1]).toBe(R1)

  const peeking = windowOf(async () => [{ path: "/r1/a.ts" }])
  showFile(peeking.window, { file: "/r1/a.ts", project: R1, peek: true })
  await vi.waitFor(() => expect(peeking.peek).toHaveBeenCalled())
  expect(peeking.open).not.toHaveBeenCalled()
  expect(peeking.sessionOf).toHaveBeenCalledWith(R1)
})

test("a file gone, a machine away or an answer lost is said, and nothing opens later (ADR 0063, decision 2; ADR 0106, law 4)", async () => {
  const warned = vi.spyOn(toast, "warning")
  const failed = vi.spyOn(toast, "error")
  const gone = windowOf(async () => [null])
  showFile(gone.window, { file: "/r1/gone.ts" })
  await vi.waitFor(() =>
    expect(warned).toHaveBeenCalledWith("No such file: /r1/gone.ts")
  )
  expect(gone.open).not.toHaveBeenCalled()

  const away = windowOf(async () => [])
  away.sessionOf.mockImplementationOnce(() => {
    throw new Error("arc is away")
  })
  showFile(away.window, { file: "/r1/a.ts" })
  expect(away.call).not.toHaveBeenCalled()
  expect(failed).toHaveBeenCalledWith("arc is away")

  const lost = windowOf(() => Promise.reject(new Error("arc went away")))
  showFile(lost.window, { file: "/r1/a.ts" })
  await vi.waitFor(() => expect(failed).toHaveBeenCalledWith("arc went away"))
  expect(lost.open).not.toHaveBeenCalled()
})

test("a file of a Copy is looked at in that Copy, and the Project's own in the Project (#3903)", async () => {
  const asked: unknown[] = []
  const inCopy = (copy?: string) => ({
    in: inCopy,
    call: async (method: string, params: object) => {
      if (method === "projects.copies")
        return [{ name: "c1", folder: "/copies/c1" }]
      asked.push([copy, params])
      return [{ path: "there" }]
    },
  })
  const open = vi.fn()
  const window = {
    here: { get: () => ({ project: R1 }) },
    sessionOf: () => inCopy(),
    open,
  } as unknown as WindowApi
  for (const file of ["/copies/c1/src/a.ts", "/r1/a.ts", "/copies/c10/a.ts"]) {
    open.mockClear()
    showFile(window, { file })
    await vi.waitFor(() => expect(open).toHaveBeenCalled())
  }
  expect(asked).toEqual([
    ["c1", { paths: ["/copies/c1/src/a.ts"] }],
    [undefined, { paths: ["/r1/a.ts"] }],
    [undefined, { paths: ["/copies/c10/a.ts"] }],
  ])
})
