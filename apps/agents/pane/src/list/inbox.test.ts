import type { ProjectId } from "@banda/contract"
import type { ListedThread, ThreadList } from "@banda/contract/agents"
import type { InboxPiece } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { takeInbox } from "./inbox"

const project = "p" as ProjectId

const row = (id: string, updated_at: number): ListedThread => ({
  id,
  agent: "a",
  harness: "fake",
  title: id,
  updated_at,
  asking: [],
})

const listed = (list: ThreadList): InboxPiece => ({
  type: "listed",
  project,
  module: "agents",
  list: list as never,
})

test("a list from the inbox takes each row that changed in its place by its time, drops those gone, and its other fields as said", () => {
  const first = takeInbox(
    undefined,
    listed({
      at: 5,
      tasks: [row("t3", 30), row("t2", 20), row("t1", 10)],
      arcs: { unread: 1, of: [] },
      went: [{ thread: "t9", to: "q" as ProjectId }],
    } as ThreadList)
  )
  expect(first?.list.tasks.map((task) => task.id)).toEqual(["t3", "t2", "t1"])
  expect((first?.list as { left?: unknown }).left).toEqual([
    { item: "t9", to: "q" },
  ])
  const moved = takeInbox(first, {
    type: "moved",
    project,
    module: "agents",
    rows: [row("t1", 40)] as never,
    gone: ["t2"],
    head: { arcs: { unread: 3, of: [] }, went: null },
  })
  expect(moved?.list.tasks.map((task) => task.id)).toEqual(["t1", "t3"])
  expect(moved?.list.arcs).toEqual({ unread: 3, of: [] })
  // What left is none once the engine says none.
  expect((moved?.list as { left?: unknown }).left).toBeUndefined()
})

test("before its list, the inbox's changes and doings are let go", () => {
  const doing: InboxPiece = {
    type: "doing",
    project,
    module: "agents",
    piece: { all: true, threads: [] } as never,
  }
  expect(takeInbox(undefined, doing)).toBeUndefined()
  const moved: InboxPiece = { type: "moved", project, module: "agents" }
  expect(takeInbox(undefined, moved)).toBeUndefined()
})
