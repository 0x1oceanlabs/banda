import { expect, test, vi } from "vitest"
import type { Engine, Event } from "@banda/contract"
import type { TaskCard, ThreadList } from "@banda/contract/agents"
import { READ_AGAIN } from "@banda/ui/hooks/use-live"
import { cardOf, titleSource } from "./NoticeTask"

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

test("a Task's title is read once for all its lines, again as it is renamed, and stays once it left", async () => {
  const answers = [[{ id: "t1", title: "The docs" }], []]
  const call = vi.fn(() => Promise.resolve({ at: 4, tasks: answers.shift() }))
  const engine = { call } as unknown as Engine
  const line = titleSource(engine, "there", "t1")
  const other = titleSource(engine, "there", "t1")
  const [read, same] = await Promise.all([line.read(), other.read()])
  expect(read).toEqual({ at: 4, title: "The docs" })
  expect(same).toEqual(read)
  expect(call.mock.calls).toEqual([
    ["agents.tasks", { task: "t1" }, { project: "there" }],
  ])
  expect(line.filter).toEqual({
    module: "agents",
    subject: "t1",
    kinds: ["thread.renamed"],
  })
  expect(line.apply(read, {} as Event)).toBe(READ_AGAIN)
  expect((await line.read()).title).toBe("The docs")
})
