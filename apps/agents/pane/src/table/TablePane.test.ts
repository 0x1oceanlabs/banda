import type { ProjectId } from "@banda/contract"
import type { WindowApi } from "@banda/ui/module"
import { expect, test, vi } from "vitest"
import type { QuestionBody } from "../thread/asks"
import { tablesThrough } from "./look"
import { textOf } from "./parts"
import { showTable, tablePane } from "./TablePane"

const R1 = "r1" as ProjectId

function windowOf() {
  const [open, peek] = [vi.fn(), vi.fn()]
  return { window: { open, peek } as unknown as WindowApi, open, peek }
}

test("a reply's table is looked at in Quick Look, and kept as a Pane only when asked (ADR 0193, decision 2)", () => {
  const looked = windowOf()
  showTable.run(looked.window, { thread: "t", entry: "e", nth: 1, project: R1 })
  expect(looked.open).not.toHaveBeenCalled()
  expect(looked.peek).toHaveBeenCalledWith(
    expect.objectContaining({
      kind: "agents.table",
      args: { thread: "t", entry: "e", nth: 1 },
    }),
    R1,
    { whole: false }
  )

  const kept = windowOf()
  showTable.run(kept.window, {
    thread: "t",
    entry: "e",
    nth: 0,
    project: R1,
    keep: true,
  })
  expect(kept.peek).not.toHaveBeenCalled()
  expect(kept.open).toHaveBeenCalledWith(
    expect.objectContaining({
      kind: "agents.table",
      args: { thread: "t", entry: "e", nth: 0 },
    }),
    R1,
    { again: false }
  )
})

test("a table with no Task, message or place among the message's opens nothing", () => {
  const none = windowOf()
  showTable.run(none.window, { entry: "e", nth: 0 })
  showTable.run(none.window, { thread: "t", nth: 0 })
  showTable.run(none.window, { thread: "t", entry: "e" })
  showTable.run(none.window, { thread: "t", entry: "e", nth: -1 })
  showTable.run(none.window, { thread: "t", entry: "e", nth: 1.5 })
  showTable.run(none.window, { thread: "t", entry: "e", nth: 0, part: false })
  expect(none.peek).not.toHaveBeenCalled()
  expect(none.open).not.toHaveBeenCalled()
})

test("the source of a Question's table survives an answer and does not depend on the visible choice (#4915)", () => {
  const question: QuestionBody = {
    kind: "question",
    state: "answered",
    title: "Where?",
    plan: "Plan",
    about: "Background",
    choices: [],
    form: [
      {
        id: "where",
        title: "",
        description: "Field",
        required: true,
        secret: false,
        input: {
          kind: "choice",
          choices: [
            { value: "a", name: "One", preview: "First" },
            {
              value: "b",
              name: "Two",
              description: "Other",
              preview: "Second",
            },
          ],
        },
      },
    ],
    values: { where: "a" },
  }
  expect(textOf(question, "plan")).toBe("Plan")
  expect(textOf(question, "title")).toBe("Where?")
  expect(textOf(question, "about")).toBe("Background")
  expect(textOf(question, "field.0")).toBe("Field")
  expect(textOf(question, "field.0.1.description")).toBe("Other")
  expect(textOf(question, "field.0.1.preview")).toBe("Second")
  expect(textOf(question, "field.0.2.preview")).toBeUndefined()
  expect(textOf(question, "values")).toBeUndefined()
})

test("two first tables of the same Question keep separate Panes through the action (#4915)", () => {
  const { window, open } = windowOf()
  const look = tablesThrough((id, args) => {
    expect(id).toBe("agents.table.show")
    showTable.run(window, args)
  }, R1)!
  const table = { thread: "t", entry: "q", nth: 0 }
  look({ ...table, part: "about" }, true)
  look({ ...table, part: "field.0.0.preview" }, true)
  const [about, preview] = open.mock.calls.map(([pane]) => pane.args)
  expect(about).toEqual({ ...table, part: "about" })
  expect(preview).toEqual({ ...table, part: "field.0.0.preview" })
  expect(tablePane.identity!(about)).not.toEqual(tablePane.identity!(preview))
})

test("a Thread looks at its tables through the action, as an Agent or the CLI would (window rule 3)", () => {
  const run = vi.fn()
  const look = tablesThrough(run, R1)!
  look({ thread: "t", entry: "e", nth: 2 })
  look({ thread: "t", entry: "e", nth: 0 }, true)
  expect(run.mock.calls).toEqual([
    [
      "agents.table.show",
      { thread: "t", entry: "e", nth: 2, project: R1, whole: true },
    ],
    [
      "agents.table.show",
      { thread: "t", entry: "e", nth: 0, project: R1, keep: true },
    ],
  ])
  expect(tablesThrough(undefined, R1)).toBeNull()
})

test("a chat's table is looked at over the whole window, as its host asks (#3671)", () => {
  const whole = windowOf()
  showTable.run(whole.window, {
    thread: "t",
    entry: "e",
    nth: 1,
    project: R1,
    whole: true,
  })
  expect(whole.peek).toHaveBeenCalledWith(
    expect.objectContaining({ kind: "agents.table" }),
    R1,
    { whole: true }
  )
})
