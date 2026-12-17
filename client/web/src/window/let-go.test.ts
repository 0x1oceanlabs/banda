import type { ProjectId } from "@banda/contract"
import { HERE, type KeptHosts } from "@banda/core"
import type { PaneState } from "@banda/ui/pane"
import { expect, test, vi } from "vitest"
import type { Entry, Workspaces } from "../tiling/model"

vi.mock("../registry", () => ({
  runningOf: ({ args }: PaneState) => args.runs ?? [],
}))

vi.mock("@banda/ui/components/sonner", () => ({ toast: vi.fn() }))

const { toast } = await import("@banda/ui/components/sonner")
const { leavesRunning, readsOnly, toldWhere } = await import("./let-go")

const A = "a" as ProjectId
const B = "b" as ProjectId

const entry = (project: ProjectId, kind: string, args = {}): Entry =>
  ({ id: "e1", project, pane: { kind, args } }) as Entry

/** Workspaces that show `shown` alone. */
const showing = (...shown: Entry[]) =>
  ({
    current: 0,
    list: [{ focus: 0, columns: [{ active: 0, entries: shown }] }],
  }) as unknown as Workspaces

test("a Pane that left leaves running what it kept on its machine and no Pane shows any more (#3765, #3936)", () => {
  const one = entry(A, "terminal.terminal", { runs: ["1"] })
  expect(leavesRunning(one, showing())).toBe(true)
  // A place given another shell left the first one running.
  const other = entry(A, "terminal.terminal", { runs: ["2"] })
  expect(leavesRunning(one, showing(other))).toBe(true)
  // Its title or its address changed, or another Pane shows it too.
  const titled = { ...one, pane: { ...one.pane, args: { runs: ["1"], t: 1 } } }
  expect(leavesRunning(one, showing(titled))).toBe(false)
  expect(leavesRunning(one, showing(other, { ...one, id: "e2" }))).toBe(false)
  // Another machine's, or another kind's, has its own of that ID.
  expect(leavesRunning(one, showing({ ...one, project: B }))).toBe(true)
  const tab = entry(A, "browser.browser", { runs: ["1"] })
  expect(leavesRunning(one, showing(tab))).toBe(true)
  // One of two tabs went.
  const both = entry(A, "browser.browser", { runs: ["1", "2"] })
  expect(leavesRunning(both, showing(tab))).toBe(true)
  expect(leavesRunning(tab, showing(both))).toBe(false)
  // A file's Pane, a new Task's empty tile, a terminal with no shell yet.
  expect(leavesRunning(entry(A, "files.file"), showing())).toBe(false)
})

test("a Pane of another machine closed is told of to one who works here, and not to one who only reads (#3418)", async () => {
  let state = "live"
  let member: boolean | undefined = false
  const kept = {
    member: async () => member,
    shown: () => ({ named: { name: "box" }, state: { state } }),
  } as unknown as KeptHosts
  const told = async (reads: boolean) => {
    vi.mocked(toast).mockClear()
    await toldWhere(kept, "box", async () => reads)
    return vi.mocked(toast).mock.calls.map(([words]) => words)
  }
  expect(await told(false)).toEqual([
    "Still running on box: it is not in your network. Add it in Settings → Machines.",
  ])
  expect(await told(true)).toEqual([])
  member = undefined
  expect(await told(false)).toEqual([])
  state = "away"
  expect(await told(false)).toEqual(["Closes on box once it is back"])
  expect(await told(true)).toEqual([])
})

test("one who only reads is a viewer of this machine, as its engine says; not where it does not say", async () => {
  const asked: string[] = []
  let answer: Promise<unknown> = Promise.resolve([])
  const kept = {
    engine: (host: string) => ({
      call: (method: string) => {
        asked.push(`${host} ${method}`)
        return answer
      },
    }),
  } as unknown as KeptHosts
  const as = (role: string) => [
    { you: false, role: "admin" },
    { you: true, role },
  ]
  answer = Promise.resolve(as("viewer"))
  expect(await readsOnly(kept)).toBe(true)
  answer = Promise.resolve(as("member"))
  expect(await readsOnly(kept)).toBe(false)
  answer = Promise.reject(new Error("away"))
  expect(await readsOnly(kept)).toBe(false)
  expect(asked).toEqual(Array(3).fill(`${HERE} members.list`))
})
