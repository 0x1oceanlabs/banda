import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { expect, test } from "vitest"
import type { Stores } from "../calls/stores"
import type { Plan } from "../tiling/arrange"
import { start, type Workspaces } from "../tiling/model"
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
  })
  open(terminal, P, how)
  const plan = step?.(start()) as Plan
  return (plan.command?.params as { args: unknown }).args
}

test("what a Pane in the drawer runs opens in its Copy (ADR 0145, decision 10)", () => {
  expect(askedWith({ from: "d1" })).toEqual({ copy: "c1" })
  // A key's, beside no Pane in a Copy, is in the Project's folder.
  expect(askedWith({})).toEqual({})
  // From a Pane gone since, no Copy.
  expect(askedWith({ from: "gone" })).toEqual({})
})
