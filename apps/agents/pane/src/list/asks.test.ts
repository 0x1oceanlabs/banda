/** What the Banda menu looks into of a Task that asks. */
import type { ProjectId } from "@banda/contract"
import type { Item } from "@banda/contract/agents"
import type { WindowApi } from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import { expect, test, vi } from "vitest"
import type { QuestionBody } from "../thread/asks"
import { readyOf } from "../asking/ready"
import { draftIn } from "../thread/ask-about"
import { askedRows, asksIn, letsOf } from "./asks"

vi.mock("../thread/ask-about", () => ({ draftIn: vi.fn() }))

const project = "p1" as ProjectId
const task = (more: Partial<Listed> = {}) =>
  ({
    id: "t1",
    title: "Banda UI",
    mark: "asking",
    changed: 0,
    asks: [{ by: "q1", calls: "Merge?" }, { by: "q2" }],
    pane: { kind: "agents.task", args: {} },
    ...more,
  }) as Listed

test("a Task that asks leads to its first Question, unless it is out of reach or only read", () => {
  expect(asksIn(task(), project)).toMatchObject({
    title: "Answer",
    inside: {
      id: "agents.asked.q1",
      label: "Banda UI",
      numbered: true,
      on: project,
    },
  })
  for (const more of [
    { mark: "working" },
    { asks: [] },
    { away: true },
    { manages: false },
  ] as Partial<Listed>[])
    expect(asksIn(task(more), project)).toBeUndefined()
})

test("what a side chat asks is read in it, and opens its Task", () => {
  const asks = [{ by: "q1", calls: "Run it?", side: "s1" }]
  const Find = asksIn(task({ asks }), project)!.inside.Find as (
    props: object
  ) => { props: object }
  expect(Find({}).props).toMatchObject({ task: "t1", thread: "s1", item: "q1" })
})

const at = { project, task: "t1", item: "q1" }
const question = {
  kind: "question",
  title: "Merge?",
  state: "open",
  choices: [
    { id: "both", name: "Merge both", allows: true, always: false },
    { id: "wait", name: "Not yet", allows: false, always: false },
  ],
} as QuestionBody

test("each ready answer has its number, is chosen by hand alone, and is sent as it is", async () => {
  const send = vi.fn(async () => ({ did: "", back: true as const }))
  const rows = askedRows(readyOf(question), "", at, send)
  expect(rows.map(({ title, byHand }) => [title, byHand])).toEqual([
    ["Merge both", true],
    ["Not yet", true],
  ])
  await rows[0].here?.()
  expect(send).toHaveBeenCalledExactlyOnceWith({ choice: "both" }, "Merge both")
  // With no words of the Person's own to take, they find an answer.
  const [found, ...rest] = askedRows(readyOf(question), "not", at, send)
  expect([found.title, found.byHand, rest]).toEqual(["Not yet", true, []])
})

test("an answer keeps its card's number where one before it is given in its Task alone", () => {
  const always = { id: "ever", name: "Always", allows: true, always: true }
  const [both, wait] = question.choices
  const asks = { ...question, choices: [both, always, wait] }
  const rows = askedRows(readyOf(asks), "", at, vi.fn())
  expect(rows.map(({ title, number }) => [title, number])).toEqual([
    ["Merge both", 1],
    ["Not yet", 3],
  ])
})

test("one answered, gone or that takes more leads to its Task alone", () => {
  const open = vi.fn()
  for (const body of [
    undefined,
    { ...question, state: "answered" } as QuestionBody,
    { ...question, plan: "Do it" } as QuestionBody,
  ]) {
    const [row, ...rest] = askedRows(body && readyOf(body), "", at, vi.fn())
    expect([row.title, rest]).toEqual(["Open the Task", []])
    row.run?.({ open } as unknown as WindowApi)
  }
  expect(open).toHaveBeenCalledTimes(3)
})

const form = [
  {
    id: "days",
    title: "days",
    required: true,
    secret: false,
    other: "own",
    input: {
      kind: "choice",
      default: "b",
      choices: [
        { value: "a", name: "One" },
        { value: "b", name: "Two" },
      ],
    },
  },
  {
    id: "own",
    title: "own",
    required: false,
    secret: false,
    input: { kind: "text" },
  },
]

test("where own words answer, a number alone keeps the answers, and any more is those words", async () => {
  const send = vi.fn(async () => ({ did: "", back: true as const }))
  const asks = { ...question, form, app: "agents.asks" } as QuestionBody
  const titles = (words: string) =>
    askedRows(readyOf(asks), words, at, send).map((row) => row.title)
  expect(titles("2")).toEqual(["One", "Two"])
  // No answer has that number.
  expect(titles("7")).toEqual(["“7”"])
  const [own] = askedRows(readyOf(asks), "2 days", at, send)
  expect(own.title).toBe("“2 days”")
  await own.here?.()
  expect(send).toHaveBeenCalledWith(
    { choice: "both", values: { own: "2 days" } },
    "2 days"
  )
  // Refused once the Person left, they wait in the Task's message box.
  own.unsent?.()
  expect(draftIn).toHaveBeenCalledExactlyOnceWith("p1", "t1", "2 days")
  // The Agent's own pick says so, as its card does.
  expect(
    askedRows(readyOf(asks), "", at, send).map((row) => row.aside)
  ).toEqual([undefined, "Recommended"])
})

test("own words that do not fit are refused with why", async () => {
  const short = form.map((field) =>
    field.id === "own"
      ? { ...field, input: { kind: "text", longest: 5 } }
      : field
  )
  const asks = { ...question, form: short } as QuestionBody
  const [own] = askedRows(readyOf(asks), "Purple", at, vi.fn())
  await expect(own.here?.()).rejects.toMatchObject({
    name: "Refused",
    refusal: { message: "At most 5 characters." },
  })
})

test("a yes to a call says what it lets the Agent do, as its title may be the path alone", () => {
  const title = "src/old.ts"
  const items = [
    { id: "c1", turn: "u1", body: { kind: "tool", tool: "delete", title } },
    { id: "q1", turn: "u1", body: { ...question, title } },
  ] as unknown as Item[]
  expect(letsOf(items, "q1", "Claude Code")).toBe(
    "Allow Claude Code to delete a file?"
  )
  expect(letsOf(items, "c1", "Claude Code")).toBeUndefined()
})
