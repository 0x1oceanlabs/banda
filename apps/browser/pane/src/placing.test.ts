import type { ProjectId } from "@banda/contract"
import type { WindowApi } from "@banda/ui/module"
import type { PaneState } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { hold, type Holder } from "./pages"
import { watchBeside } from "./placing"
import { type BrowserArgs, machineTab } from "./tabs"

const project = "01a28a05-0000-7000-8000-000000000001" as ProjectId

/** A window with no Thread shown, whose Panes opened are `opened`. */
const windowOf = (opened: PaneState[]) =>
  ({
    beside: () => null,
    items: { get: () => ({}) },
    open: (pane: PaneState) => void opened.push(pane),
  }) as unknown as WindowApi

test("two tabs a Task opened at once open one Pane beside it, which watches both and shows the last (#4292)", () => {
  const opened: PaneState[] = []
  const tabs = [{ tab: 100001, url: "https://a.test/" }, { tab: 100002 }]
  watchBeside(windowOf(opened), { project, thread: "t1", tabs }, false)
  expect(opened).toHaveLength(1)
  const args = opened[0]!.args as BrowserArgs
  expect(args.tabs).toMatchObject([
    { machine: 100001, url: "https://a.test/" },
    { machine: 100002 },
  ])
  expect(args.shown).toBe(1)
})

test("a browser Pane there takes them, and shows the last last, but none another Pane shows", () => {
  const watched: number[] = []
  const holder = {
    project,
    watch: (machine: number) => void watched.push(machine),
    args: () => ({ tabs: [machineTab("m1", 100001)], shown: 0 }),
  } as unknown as Holder
  const other = {
    project,
    args: () => ({ tabs: [machineTab("m9", 100009)], shown: 0 }),
  } as unknown as Holder
  const release = [hold(["m9"], other), hold(["m1"], holder)]
  const opened: PaneState[] = []
  const tabs = [100009, 100002, 100003, 100001].map((tab) => ({ tab }))
  try {
    watchBeside(windowOf(opened), { project, thread: "t1", tabs }, false)
  } finally {
    for (const each of release) each()
  }
  expect(opened).toEqual([])
  expect(watched).toEqual([100002, 100003, 100001])
})
