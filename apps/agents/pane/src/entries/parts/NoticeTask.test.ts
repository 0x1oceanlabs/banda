import { expect, test } from "vitest"
import type { TaskCard, ThreadList } from "@banda/contract/agents"
import { cardOf } from "./NoticeTask"

const card = (task: string, project: string): TaskCard =>
  ({ task, project, title: `Task ${task}` }) as TaskCard

test("a notice's Task is found in its own Project's cards or another's, by both IDs", () => {
  const list = {
    cards: [card("t1", "here")],
    elsewhere: [card("t2", "there"), card("t3", "there")],
  } as ThreadList
  const of = (thread: string, project: string) =>
    cardOf(list, { thread, project } as never)?.title
  expect(of("t1", "here")).toBe("Task t1")
  expect(of("t3", "there")).toBe("Task t3")
  // One the read did not find, or of another Project, names nothing.
  expect(of("t4", "there")).toBeUndefined()
  expect(of("t2", "here")).toBeUndefined()
})
