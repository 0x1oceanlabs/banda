import type { Engine, ProjectId } from "@banda/contract"
import type { AnyPaneKind } from "@banda/ui/module"
import { paneOf } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { firstOf, insteadOf, type Kinds } from "./launcher"

const kind = (id: string, more: Partial<AnyPaneKind> = {}): AnyPaneKind =>
  ({
    kind: id,
    name: id,
    title: () => id,
    Pane: () => null,
    ...more,
  }) as AnyPaneKind

// A kind with no start, then a Task-like one that says what it shows, then
// one whose start is all it has.
const list = kind("list.list")
const task = kind("task.task", {
  start: { thread: null, account: "" },
  shows: (args) => (args.thread as string | null) ?? null,
})
const shell = kind("shell.shell", { start: {} })
const kinds: Kinds = { all: [list, task, shell], runs: () => true }
const props = {
  engine: {} as Engine,
  open: () => {},
  close: () => {},
  project: "p" as ProjectId,
}

test("a new tile opens as the first kind that has a start", () => {
  expect(firstOf(kinds)).toBe(task)
  expect(firstOf({ ...kinds, all: [list] })).toBeUndefined()
})

test("the first kind is offered the others while it shows nothing yet, whatever was picked for it (ADR 0143, decision 2)", () => {
  // Not started: its start as it is, and with an account picked for it.
  expect(insteadOf(kinds, task, paneOf(task, task.start!), props)).toBeTruthy()
  expect(
    insteadOf(kinds, task, paneOf(task, { thread: null, account: "a" }), props)
  ).toBeTruthy()
  // Once it shows a thing, nothing is offered in its place.
  expect(
    insteadOf(kinds, task, paneOf(task, { thread: "t1", account: "a" }), props)
  ).toBeUndefined()
})

test("no other kind is offered anything, at its start or not", () => {
  expect(
    insteadOf(kinds, shell, paneOf(shell, shell.start!), props)
  ).toBeUndefined()
  expect(insteadOf(kinds, list, paneOf(list, {}), props)).toBeUndefined()
})
