/** What of a Question the Banda menu answers there. */
import type { Choice, Field } from "@banda/contract/agents"
import { expect, test } from "vitest"
import type { QuestionBody } from "../thread/asks"
import { readyOf } from "./ready"

const choice = (id: string, allows: boolean, always = false): Choice => ({
  id,
  name: id,
  allows,
  always,
})
const yesNo = [choice("yes", true), choice("no", false)]
const question = (more: Partial<QuestionBody> = {}) =>
  ({
    kind: "question",
    title: "Merge it?",
    choices: yesNo,
    state: "open",
    ...more,
  }) as QuestionBody
const colour: Field = {
  id: "colour",
  title: "Colour",
  required: true,
  secret: false,
  other: "own",
  input: {
    kind: "choice",
    default: "red",
    choices: [
      { value: "red", name: "Red", description: "Warm" },
      { value: "blue", name: "Blue" },
    ],
  },
} as Field
const own: Field = {
  id: "own",
  title: "Something else",
  required: false,
  secret: false,
  input: { kind: "text", longest: 5 },
} as Field

test("a yes or no is answered by its choices, but none kept for next time", () => {
  const ready = readyOf(
    question({ choices: [...yesNo, choice("always", true, true)] })
  )
  expect(ready?.answers).toEqual([
    { id: "yes", name: "yes", reply: { choice: "yes" } },
    { id: "no", name: "no", declines: true, reply: { choice: "no" } },
  ])
  expect(ready?.own).toBeUndefined()
})

test("one question of choices goes by its field, the Agent's own pick marked, or by the Person's words", () => {
  const ready = readyOf(question({ form: [colour, own], app: "agents.asks" }))
  expect(ready?.answers).toEqual([
    {
      id: "red",
      name: "Red",
      about: "Warm",
      recommended: true,
      reply: { choice: "yes", values: { colour: "red" } },
    },
    {
      id: "blue",
      name: "Blue",
      reply: { choice: "yes", values: { colour: "blue" } },
    },
  ])
  expect(ready?.own?.("Green")).toEqual({
    choice: "yes",
    values: { own: "Green" },
  })
  expect(ready?.own?.("Purple")).toEqual({ refused: "At most 5 characters." })
  // A default of a Harness's form is no word of its Agent.
  expect(
    readyOf(question({ form: [colour, own] }))?.answers[0].recommended
  ).toBeUndefined()
})

test("what takes more than a pick is answered in its Task", () => {
  const field = { ...colour, other: undefined }
  const shown = {
    ...field,
    input: {
      kind: "choice",
      choices: [{ value: "a", name: "A", preview: "…" }],
    },
  } as Field
  for (const more of [
    { plan: "Do it" },
    { moves_to: "codex" },
    { form: [field, { ...field, id: "size" }] },
    { form: [shown] },
    { form: [{ ...field, secret: true }] },
    { form: [own] },
  ] as Partial<QuestionBody>[])
    expect(readyOf(question(more))).toBeUndefined()
})
