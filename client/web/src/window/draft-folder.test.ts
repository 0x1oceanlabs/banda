import { type ProjectId, Refused } from "@banda/contract"
import { toast } from "@banda/ui/components/sonner"
import type { PaneState } from "@banda/ui/pane"
import { afterEach, expect, test, vi } from "vitest"
import { entries, type Entry, type Workspaces } from "../tiling/model"
import { draftAt, folderFirst } from "./draft-folder"

const NONE = "machine" as ProjectId
const P = "p1" as ProjectId
const OWN = "own" as ProjectId
/** The No Project of a machine the window does not reach. */
const AWAY = "away" as ProjectId
const pane = (kind: string, args = {}): PaneState => ({ kind, args })
const terminal = pane("terminal.terminal")
const draftIn = (project: ProjectId, args = {}): Entry => ({
  id: "d",
  project,
  pane: pane("agents.task", { thread: null, scratchCommand: "c1", ...args }),
})

afterEach(() => vi.restoreAllMocks())

/** The window with `lead` and a browser in one Group, as `open` is asked
 * of a Pane beside it. */
function windowWith(lead: Entry) {
  let state = {
    current: 0,
    list: [
      {
        id: "w",
        focus: 0,
        columns: [
          { id: "a", group: "g", active: 0, entries: [lead] },
          {
            id: "b",
            group: "g",
            active: 0,
            entries: [
              { id: "x", project: lead.project, pane: pane("browser.browser") },
            ],
          },
        ],
      },
    ],
  } as Workspaces
  const command = vi.fn(() => Promise.resolve({ id: OWN }))
  const call = () => Promise.resolve([{ id: OWN }])
  const tiling = {
    drawnNow: () => state,
    update: vi.fn((id: string, { args }: PaneState) => {
      state = structuredClone(state)
      entries(state).find((one) => one.id === id)!.pane.args = args
    }),
  }
  const folder = folderFirst({
    machines: { get: () => [{ machine: NONE }] },
    get: () => [{ machine: AWAY }],
    sessionOf: () => ({ command, call }),
    hostOf: () => undefined,
    paneOn: (_: ProjectId, one: PaneState) => one,
  } as unknown as Parameters<typeof folderFirst>[0])
  const opened: ProjectId[] = []
  const froms: string[] = []
  const focuses: boolean[] = []
  /** Those that open with the Task there already. */
  const after: string[] = []
  const open = (one: PaneState, from?: string) =>
    folder(
      lead.project,
      one,
      draftAt(tiling, from),
      (into, { from, focus = true, sent }) => {
        opened.push(into)
        froms.push(from)
        focuses.push(focus)
        if (sent) after.push(from)
      }
    )
  /** Another Pane in the lead's place, of `project`: the draft moved
   * there, or its Task as its message went. */
  const becomes = (project: ProjectId) => {
    state = structuredClone(state)
    state.list[0]!.columns[0]!.entries[0] = { ...draftIn(project), id: "e" }
  }
  /** A workspace above, and the browser closed or still there. */
  const shift = (browser: boolean, current = 1) => {
    state = structuredClone(state)
    if (!browser) state.list[0]!.columns.splice(1)
    state.list.unshift({ ...state.list[0]!, id: "v", columns: [] })
    state.current = current
  }
  /** Its Person goes to another Task. */
  const go = () => {
    state = structuredClone(state)
    const entry = { ...draftIn(P), id: "o" }
    state.list[0]!.columns.push({
      id: "c",
      group: "h",
      active: 0,
      entries: [entry],
    } as (typeof state.list)[0]["columns"][0])
    state.list[0]!.focus = 2
  }
  return {
    command,
    tiling,
    open,
    opened,
    froms,
    focuses,
    after,
    becomes,
    shift,
    go,
  }
}

test("a terminal, the Diff or Files beside a draft in No Project opens in the folder the draft makes and keeps, from any Pane of its Group (#3497)", async () => {
  const { command, tiling, open, opened } = windowWith(draftIn(NONE))
  await open(terminal)
  expect(opened).toEqual([OWN])
  expect(command).toHaveBeenCalledWith(
    "projects.create",
    { scratch: true },
    undefined,
    "c1"
  )
  expect(tiling.drawnNow().list[0]!.columns[0]!.entries[0]!.pane.args).toEqual({
    thread: null,
    scratchCommand: "c1",
    scratch: OWN,
  })
  // The next ones open in that one, asked from the browser beside it too.
  await open(pane("git.diff"), "x")
  await open(pane("files.tree"), "d")
  await open(pane("files.file", { path: "/a" }), "x")
  expect(opened).toEqual([OWN, OWN, OWN, OWN])
  expect(command).toHaveBeenCalledOnce()
  expect(tiling.update).toHaveBeenCalledOnce()
})

test("a draft moved to a Project while its folder is made opens nothing; one whose message went has its Task there, and it opens beside that", async () => {
  const moved = windowWith(draftIn(NONE))
  const one = moved.open(terminal)
  moved.becomes(P)
  await one
  expect(moved.opened).toEqual([])
  expect(moved.tiling.update).not.toHaveBeenCalled()

  const sent = windowWith(draftIn(NONE))
  const asked = [sent.open(terminal, "d"), sent.open(terminal, "x")]
  sent.becomes(OWN)
  await Promise.all(asked)
  expect(sent.opened).toEqual([OWN, OWN])
  expect(sent.froms).toEqual(["e", "x"])
  // Beside the Task, never instead of it.
  expect(sent.after).toEqual(["e", "x"])
  expect(sent.tiling.update).not.toHaveBeenCalled()
})

test("a workspace that came above it, or the tab it was asked from closed, meanwhile: it opens beside the draft still", async () => {
  for (const [browser, from] of [
    [true, "x"],
    [false, "d"],
  ] as const) {
    const { open, opened, froms, shift, tiling } = windowWith(draftIn(NONE))
    const asked = open(terminal, "x")
    shift(browser)
    await asked
    expect([opened, froms]).toEqual([[OWN], [from]])
    expect(tiling.update).toHaveBeenCalledOnce()
  }
})

test("it takes no keys from a Person who went to an empty workspace meanwhile", async () => {
  const { open, opened, focuses, shift } = windowWith(draftIn(NONE))
  const asked = open(terminal, "d")
  shift(true, 0)
  await asked
  expect([opened, focuses]).toEqual([[OWN], [false]])
})

test("it takes no keys from a Person who went to another Task meanwhile", async () => {
  const { open, opened, focuses, go } = windowWith(draftIn(NONE))
  await open(terminal)
  const asked = open(terminal, "d")
  go()
  await asked
  expect([opened, focuses]).toEqual([
    [OWN, OWN],
    [true, false],
  ])
})

test("of two Tasks in one Group, the draft it is asked from makes its folder, or from a tab the one of its Project; and that one's Task is found", async () => {
  const { tiling, go } = windowWith(draftIn(NONE))
  go()
  tiling.drawnNow().list[0]!.columns[2]!.group = "g"
  expect(draftAt(tiling, "o")?.entry.id).toBe("o")
  expect(draftAt(tiling)?.entry.id).toBe("o")
  expect(draftAt(tiling, "x")?.entry.id).toBe("d")

  // A started Task of a Project stands first.
  const second = windowWith(draftIn(P))
  second.go()
  const [column] = second.tiling.drawnNow().list[0]!.columns.slice(-1)
  Object.assign(column!, { group: "g" })
  Object.assign(column!.entries[0]!, { project: NONE })
  second.tiling.drawnNow().list[0]!.columns[1]!.entries[0]!.project = NONE
  const draft = draftAt(second.tiling, "x")
  expect(draft?.entry.id).toBe("o")
  Object.assign(column!.entries[0]!, { id: "t", project: OWN })
  expect(draft?.now(OWN)).toEqual({
    lead: column!.entries[0],
    from: "x",
  })
})

test("beside a draft of a machine out of reach it waits too, to be refused in that machine's words", async () => {
  const said = vi.spyOn(toast, "error").mockReturnValue("t")
  const { command, open, opened } = windowWith(draftIn(AWAY))
  command.mockRejectedValue(new Error("away"))
  await open(terminal)
  expect(opened).toEqual([])
  expect(said).toHaveBeenCalledOnce()
})

test("no folder is waited for by a browser, beside a draft in a Project, or in no Group", () => {
  const { command, open } = windowWith(draftIn(NONE))
  expect(open(pane("browser.browser"))).toBeUndefined()
  expect(open(terminal, "gone")).toBeUndefined()
  expect(windowWith(draftIn(P)).open(terminal)).toBeUndefined()
  expect(command).not.toHaveBeenCalled()
})

test("a folder that cannot be made opens nothing, and says why", async () => {
  const said = vi.spyOn(toast, "error").mockReturnValue("t")
  const { command, tiling, open, opened } = windowWith(draftIn(NONE))
  command.mockRejectedValue(
    new Refused({ code: "forbidden", message: "Not here." })
  )
  await open(terminal)
  expect(opened).toEqual([])
  expect(tiling.update).not.toHaveBeenCalled()
  expect(said).toHaveBeenCalledWith("Terminal did not open", {
    description: "Not here.",
  })
})
