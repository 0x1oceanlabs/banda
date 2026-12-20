import { expect, test } from "vitest"
import type { TaskCard, ThreadList } from "@banda/contract/agents"
import { cardOf } from "./NoticeTask"

const card = (task: string, project: string): TaskCard =>
  ({ task, project, title: `Task ${task}` }) as TaskCard

test("a notice's Task is found in its own Project's cards or another's, wherever it went since", () => {
  const list = {
    cards: [card("t1", "here")],
    elsewhere: [card("t2", "there"), card("t3", "moved")],
  } as ThreadList
  expect(cardOf(list, "t1")?.title).toBe("Task t1")
  expect(cardOf(list, "t3")?.title).toBe("Task t3")
  // One the read did not find names nothing; nor does a list with none.
  expect(cardOf(list, "t4")).toBeUndefined()
  expect(cardOf({} as ThreadList, "t1")).toBeUndefined()
})
