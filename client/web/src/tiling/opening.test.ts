import type { ProjectId } from "@banda/contract"
import type { Closed } from "@banda/contract/workspaces"
import type { PaneState } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { identityOf } from "../registry"
import { TILING_ACTIONS, type Tiling } from "./actions"
import { closedIn as closedBy } from "./card"
import { type Column, type Entry, focused, type Workspaces } from "./model"
import { openingFrom, openingHere, reopening } from "./opening"

/** As the card reads it, by the registry's identity. */
const closedIn = (state: Workspaces) => closedBy(state, identityOf)

const project = "p" as ProjectId

const entry = (id: string, kind: string, args = {}): Entry => ({
  id,
  project,
  pane: { kind, args } as PaneState,
})

const column = (id: string, entries: Entry[], group?: string): Column => ({
  id,
  entries,
  active: 0,
  ...(group !== undefined && { group }),
})

const kept = (group: string, kind: string, args = {}): Closed =>
  ({ group, project, kind, args }) as Closed

/** One workspace of `columns`, the focus in the column at `focus`. */
const workspaces = (
  columns: Column[],
  closed: Closed[],
  focus = 0
): Workspaces => ({
  list: [{ id: "w", columns, focus, closed }],
  current: 0,
})

const thread = (id: string) => entry(id, "agents.thread", { thread: id })

test("what the Group in focus closed last comes back by one call, and another Group's does not", () => {
  const state = workspaces(
    [column("a", [thread("t")], "g"), column("b", [thread("u")], "h")],
    [kept("h", "browser.browser", { url: "https://banda.so" })]
  )
  expect(closedIn(state)).toBeUndefined()
  expect(reopening(state)).toBeUndefined()
  const there = { ...state, list: [{ ...state.list[0], focus: 1 }] }
  expect(closedIn(there)?.kind).toBe("browser.browser")
  expect(reopening(there)).toEqual({
    command: { method: "workspaces.reopen", params: { group: "h" } },
  })
  // And its key is its own only then: with none to bring back it goes
  // on to the Pane, as to a terminal's program.
  const key = TILING_ACTIONS.find(({ id }) => id === "pane.reopen")
  const drawing = (drawn: Workspaces) => ({ drawn: () => drawn }) as Tiling
  expect(key?.when?.(drawing(state))).toBe(false)
  expect(key?.when?.(drawing(there))).toBe(true)
})

test("a Pane in no Group has none to bring back", () => {
  const state = workspaces(
    [column("a", [entry("x", "browser.browser")])],
    [kept("g", "browser.browser")]
  )
  expect(closedIn(state)).toBeUndefined()
})

test("nothing comes back while a Pane that is the same one by its kind stands, whatever its other args", () => {
  // Changes is one Pane of a Project by its kind (`identity`), which the
  // engine does not know: it keeps the one closed by all its args.
  const closed = [kept("g", "git.diff", { file: "a.ts" })]
  const alone = workspaces([column("a", [thread("t")], "g")], closed)
  expect(closedIn(alone)?.kind).toBe("git.diff")
  const again = workspaces(
    [
      column("a", [thread("t")], "g"),
      column("b", [entry("d", "git.diff", { file: "b.ts" })]),
    ],
    closed
  )
  expect(closedIn(again)).toBeUndefined()
  expect(reopening(again)).toBeUndefined()
})

test("in the new window's card, + opens a Diff shown in another Task's Group again in this one; one in its own Group gets the focus (#3245)", () => {
  const placing = { flow: "row" as const, scratch: () => false }
  const diff = { kind: "git.diff", args: { scope: "changes" } } as PaneState
  const state = workspaces(
    [
      column("a", [thread("t")], "g"),
      column("b", [thread("u")], "h"),
      column("c", [entry("d", "git.diff", { scope: "changes" })], "h"),
    ],
    []
  )
  // The old window's road goes to the one there.
  const there = openingFrom(state, project, diff, placing, "t", "group")
  expect(there && "list" in there && focused(there)?.id).toBe("d")
  // The card's opens it again, beside this Agent.
  const here = openingHere(state, project, diff, placing, "t", "group")
  expect(here).toMatchObject({
    command: {
      method: "workspaces.open",
      params: { kind: "git.diff", again: true, from: "t" },
    },
  })
  // From the Task whose Group shows it, it is the one there.
  const own = openingHere(state, project, diff, placing, "u", "group")
  expect(own && "list" in own && focused(own)?.id).toBe("d")
})

test("in the card, the Diff this Task's Group has is the one, though another Task's stands first; a Pane in no Group opens as before (#3245)", () => {
  const placing = { flow: "row" as const, scratch: () => false }
  const diff = { kind: "git.diff", args: { scope: "changes" } } as PaneState
  const state = workspaces(
    [
      column("b", [thread("u")], "h"),
      column("c", [entry("d", "git.diff", { scope: "changes" })], "h"),
      column("a", [thread("t")], "g"),
      column("e", [entry("d2", "git.diff", { scope: "changes" })], "g"),
    ],
    []
  )
  const mine = openingHere(state, project, diff, placing, "t", "group")
  expect(mine && "list" in mine && focused(mine)?.id).toBe("d2")
  const loose = workspaces(
    [column("x", [entry("l", "browser.browser")]), ...state.list[0].columns],
    []
  )
  // As the old road: to the first one there is.
  const away = openingHere(loose, project, diff, placing, "l", "group")
  expect(away && "list" in away && focused(away)?.id).toBe("d")
})

test("what a tab of the panel opens stands in its own tile, and from the Thread beside it, so a click splits nothing (#2742, row 40)", () => {
  const placing = { flow: "row" as const, scratch: () => false }
  const file = { kind: "files.file", args: { path: "a.ts" } } as PaneState
  const state = workspaces(
    [
      column("a", [thread("t")], "g"),
      column("b", [entry("x", "files.files"), entry("z", "git.diff")], "g"),
    ],
    []
  )
  const place = (from: string, at?: "group" | "below") => {
    const step = openingHere(state, project, file, placing, from, at)
    const command = step && "command" in step ? step.command : undefined
    if (command?.method !== "workspaces.open") throw step
    return command.params.place
  }
  for (const at of [undefined, "group", "below"] as const) {
    expect(place("x", at)).toEqual({ to: "stack", column: "b", index: 1 })
    expect(place("t", at)).toBeUndefined()
  }
})

test("the lower tile's + opens under its last Pane, in this Task's Group, though another Task shows the same (#2742, row 40)", () => {
  const placing = { flow: "row" as const, scratch: () => false }
  const diff = { kind: "git.diff", args: { scope: "changes" } } as PaneState
  const state = workspaces(
    [
      column("a", [thread("t")], "g"),
      column("b", [entry("x", "files.files")], "g"),
      column("c", [entry("y", "files.file")], "g"),
      column("d", [thread("u")], "h"),
      column("e", [entry("d1", "git.diff", { scope: "changes" })], "h"),
    ],
    []
  )
  expect(
    openingHere(state, project, diff, placing, "y", "below")
  ).toMatchObject({
    command: {
      method: "workspaces.open",
      params: {
        kind: "git.diff",
        place: { to: "stack", column: "c", index: 1 },
      },
    },
  })
})
