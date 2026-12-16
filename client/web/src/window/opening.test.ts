import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { expect, test } from "vitest"
import type { Stores } from "../calls/stores"
import type { Plan } from "../tiling/arrange"
import { focused, start, type Workspaces } from "../tiling/model"
import type { Placing } from "../tiling/opening"
import { openerOf } from "./opening"

const P = "p1" as ProjectId
const task: PaneState = {
  kind: "agents.task",
  args: { thread: "t1", harness: "claude", title: "T", worksIn: "c1" },
}
const terminal: PaneState = { kind: "terminal.terminal", args: {} }

/** The args a Pane is asked of the engine with, as the Window opens it
 * with `how`, the drawer showing a Task in Copy c1. */
function askedWith(how: { from?: string }) {
  const plan = stepOf(terminal, how) as Plan
  return (plan.command?.params as { args: unknown }).args
}

/** What the Window's `open` makes of `state`, in the new window's `card`
 * or the old one. */
function stepOf(
  pane: PaneState,
  how: Parameters<ReturnType<typeof openerOf>>[2],
  state = start(),
  card = false
) {
  let step: ((w: Workspaces) => unknown) | undefined
  const open = openerOf({
    drawer: {
      into: () => undefined,
      drawn: { id: "d1", project: P, pane: task },
    },
    sheet: { show: () => undefined },
    peek: { peekNow: { current: null }, setPeek: () => undefined },
    change: (how) => {
      step = how as (w: Workspaces) => unknown
      return Promise.resolve(undefined)
    },
    stores: {} as Stores,
    home: P,
    placing: { scratch: () => false } as unknown as Placing,
    card: () => card,
  })
  open(pane, P, how)
  return step?.(state)
}

test("what a Pane in the drawer runs opens in its Copy (ADR 0145, decision 10)", () => {
  expect(askedWith({ from: "d1" })).toEqual({ copy: "c1" })
  // A key's, beside no Pane in a Copy, is in the Project's folder.
  expect(askedWith({})).toEqual({})
  // From a Pane gone since, no Copy.
  expect(askedWith({ from: "gone" })).toEqual({})
})

test("in the card, what a click in a Task opens stands in that Task, though another Task shows the same; a Task is gone to where it stands", () => {
  const table: PaneState = {
    kind: "agents.table",
    args: { thread: "t1", entry: "e", nth: 0 },
  }
  const other: PaneState = { kind: "agents.task", args: { thread: "t2" } }
  const column = (id: string, pane: PaneState, group: string) => ({
    id: `c-${id}`,
    entries: [{ id, project: P, pane }],
    active: 0,
    group,
  })
  const state = {
    list: [
      {
        id: "w",
        columns: [
          column("a", task, "g"),
          column("b", other, "h"),
          column("x", table, "h"),
        ],
        focus: 0,
      },
    ],
    current: 0,
  } as unknown as Workspaces
  const how = { from: "a", via: "click", again: false, update: true } as const
  expect(stepOf(table, how, state, true)).toMatchObject({
    command: {
      method: "workspaces.open",
      params: { kind: "agents.table", from: "a", via: "click" },
    },
  })
  // One that leaves the focus opens here too, in sight, not over there.
  expect(stepOf(table, { ...how, focus: false }, state, true)).toMatchObject({
    command: { method: "workspaces.open", params: { from: "a" } },
    focus: false,
  })
  // One here already keeps what it shows, unless it is to take these args.
  const mine = { ...how, from: "b" }
  const named = { ...table, args: { ...table.args, title: "T" } } as PaneState
  expect(stepOf(named, mine, state, true)).toMatchObject({
    command: { method: "workspaces.update", params: { pane: "x" } },
  })
  const kept = stepOf(named, { ...mine, update: undefined }, state, true)
  expect(focused(kept as Workspaces)?.id).toBe("x")
  // The old window goes to the one there is, and a Task is never twice.
  const focus = (step: unknown) => focused(step as Workspaces)?.id
  expect(focus(stepOf(table, how, state))).toBe("x")
  expect(focus(stepOf(other, { ...how, update: undefined }, state, true))).toBe(
    "b"
  )
})
