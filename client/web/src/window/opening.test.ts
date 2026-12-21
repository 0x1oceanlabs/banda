import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { expect, test, vi } from "vitest"
import type { Stores } from "../calls/stores"
import type { Plan } from "../tiling/arrange"
import { focused, start, type Workspaces } from "../tiling/model"
import { closing, type Placing } from "../tiling/opening"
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
  card = false,
  hideList = () => false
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
    hideList,
    card: () => card,
  })
  open(pane, P, how)
  return step?.(state)
}

test("what a key opens takes the list over the Panes away; what a click in a tile opens, or takes no focus, leaves it (#4870)", () => {
  const goes = (how: Parameters<typeof stepOf>[1]) => {
    const hideList = vi.fn(() => true)
    stepOf(terminal, how, start(), true, hideList)
    return hideList.mock.calls.length
  }
  expect(goes({ via: "key" })).toBe(1)
  expect(goes({ via: "key", focus: false })).toBe(0)
  expect(goes({ via: "click", from: "d1" })).toBe(0)
  expect(goes({})).toBe(0)
})

test("the Pane in focus closes by the key that opens it, but not from under the list, which only shows it (#4870)", () => {
  const state = {
    list: [
      {
        id: "w",
        columns: [
          {
            id: "c",
            entries: [{ id: "x", project: P, pane: terminal }],
            active: 0,
          },
        ],
        focus: 0,
      },
    ],
    current: 0,
  } as unknown as Workspaces
  const by = (listed: boolean) =>
    stepOf(
      terminal,
      { via: "key", toggle: true, again: false },
      state,
      true,
      () => listed
    )
  expect(by(false)).toEqual(closing("x"))
  expect(focused(by(true) as Workspaces)?.id).toBe("x")
})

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

test("in the card, what a key or the Banda menu opens while a Task is there is a tab beside its Agent, and never another Task's; with none it opens alone, as does what no action opens (#3956)", () => {
  const diff: PaneState = { kind: "git.diff", args: {} }
  const files: PaneState = { kind: "files.tree", args: {} }
  const other: PaneState = { kind: "agents.task", args: { thread: "t2" } }
  const column = (id: string, pane: PaneState, group?: string) => ({
    id: `c-${id}`,
    entries: [{ id, project: P, pane }],
    active: 0,
    ...(group !== undefined && { group }),
  })
  const shown = (focus: number) =>
    ({
      list: [
        {
          id: "w",
          columns: [
            column("a", task, "g"),
            column("f", files, "g"),
            column("b", other, "h"),
            column("x", diff, "h"),
            column("l", terminal),
          ],
          focus,
        },
      ],
      current: 0,
    }) as unknown as Workspaces
  const key = { again: false, via: "key" } as const
  // The Diff another Task has opens again in this one, beside its Agent.
  expect(stepOf(diff, key, shown(0), true)).toMatchObject({
    command: {
      method: "workspaces.open",
      params: { kind: "git.diff", from: "a", via: "click" },
    },
  })
  // A terminal each press, the one there or not; from a tab of the panel
  // in focus too, beside the Agent and not below that tab.
  for (const focus of [0, 1])
    expect(stepOf(terminal, { via: "key" }, shown(focus), true)).toMatchObject({
      command: { params: { kind: "terminal.terminal", from: "a" } },
    })
  // In the Task that has it, it is the one there.
  expect(focused(stepOf(diff, key, shown(2), true) as Workspaces)?.id).toBe("x")
  const alone = (step: unknown) =>
    (step as Plan).command?.params as { via?: string; from?: string }
  // A Task opens as a key opens it; a Pane alone in the card beside no
  // Group; what no action opens, as the Sheet's, where the Flow says; and
  // the old window's key as before.
  expect(focused(stepOf(other, key, shown(0), true) as Workspaces)?.id).toBe(
    "b"
  )
  expect(
    alone(stepOf(terminal, { via: "key" }, shown(4), true))
  ).toHaveProperty("via", "key")
  expect(alone(stepOf(terminal, {}, shown(0), true))).not.toHaveProperty(
    "via",
    "click"
  )
  expect(alone(stepOf(terminal, { via: "key" }, shown(0)))).toHaveProperty(
    "via",
    "key"
  )
})
