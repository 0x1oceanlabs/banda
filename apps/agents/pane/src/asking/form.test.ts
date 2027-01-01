import type { Field } from "@banda/contract/agents"
import { expect, test } from "vitest"
import {
  asked,
  asksOf,
  draftOf,
  filled,
  pickIn,
  problem,
  ready,
  summary,
  takesDraft,
  writeOwn,
} from "./form"

const colours = [
  { value: "red", name: "Red" },
  { value: "blue", name: "Blue" },
]
const FORM: Field[] = [
  {
    id: "colour",
    title: "Colour",
    required: true,
    secret: false,
    input: { kind: "choice", choices: colours },
  },
  {
    id: "note",
    title: "Note",
    required: false,
    secret: false,
    input: { kind: "text", longest: 5 },
  },
  {
    id: "count",
    title: "How many",
    required: false,
    secret: false,
    input: { kind: "number", integer: true, default: 2 },
  },
  {
    id: "also",
    title: "Also",
    required: false,
    secret: false,
    input: { kind: "choices", choices: colours, default: [], most: 1 },
  },
  {
    id: "loud",
    title: "Loud",
    required: false,
    secret: false,
    input: { kind: "toggle" },
  },
]

test("a fresh form holds the Harness's defaults", () => {
  expect(draftOf(FORM)).toEqual({
    colour: "",
    note: "",
    count: "2",
    also: [],
    loud: "",
  })
})

test("the Harness gets only what was filled, as each field's kind", () => {
  const draft = { ...draftOf(FORM), colour: "blue", count: "3" }
  expect(filled(FORM, draft)).toEqual({ colour: "blue", count: 3 })
  expect(filled(FORM, { ...draft, loud: false })).toHaveProperty("loud", false)
  expect(filled(FORM, { ...draft, count: "many" })).not.toHaveProperty("count")
  expect(filled(FORM, { ...draft, note: "   " })).not.toHaveProperty("note")
})

test("a form is ready once its required fields are filled", () => {
  const draft = draftOf(FORM)
  expect(ready(FORM, draft)).toBe(false)
  expect(ready(FORM, { ...draft, colour: "red" })).toBe(true)
  expect(ready(FORM, { ...draft, colour: "   " })).toBe(false)
})

test("a form waits while a field holds what it does not take", () => {
  const draft = { ...draftOf(FORM), colour: "red" }
  const [, note, count, also] = FORM
  expect(problem(note, "too long")).toBe("At most 5 characters.")
  expect(problem(note, "ёжики")).toBeUndefined()
  expect(problem(count, "2.5")).toBe("Type a whole number.")
  expect(problem(also, ["red", "blue"])).toBe("At most 1 choice.")
  expect(ready(FORM, { ...draft, note: "too long" })).toBe(false)
  expect(ready(FORM, { ...draft, count: "2.5" })).toBe(false)
})

test("an answer reads by each field's title and each choice's name", () => {
  const values = { colour: "blue", also: ["red", "blue"], loud: true }
  expect(summary(FORM, values)).toEqual([
    { id: "colour", title: "Colour", value: "Blue" },
    { id: "also", title: "Also", value: "Red, Blue" },
    { id: "loud", title: "Loud", value: "Yes" },
  ])
})

/** Claude Code's AskUserQuestion: each question, then its own words. */
const ASK: Field[] = [
  {
    id: "question_0",
    title: "Colour",
    required: true,
    secret: false,
    input: { kind: "choice", choices: colours },
    other: "question_0_custom",
  },
  {
    id: "question_0_custom",
    title: "Other",
    required: false,
    secret: false,
    input: { kind: "text" },
  },
  {
    id: "question_1",
    title: "Also",
    required: false,
    secret: false,
    input: { kind: "choices", choices: colours, default: [] },
    other: "question_1_custom",
  },
  {
    id: "question_1_custom",
    title: "Other",
    required: false,
    secret: false,
    input: { kind: "text" },
  },
]

test("a question's own words go with it, not on a page of their own", () => {
  expect(asked(ASK).map((field) => field.id)).toEqual([
    "question_0",
    "question_1",
  ])
  expect(asked(FORM)).toEqual(FORM)
})

test("a required question is answered by a choice or by one's own words", () => {
  const draft = draftOf(ASK)
  expect(ready(ASK, draft)).toBe(false)
  expect(ready(ASK, { ...draft, question_0: "red" })).toBe(true)
  expect(ready(ASK, { ...draft, question_0_custom: "Teal" })).toBe(true)
  expect(ready(ASK, { ...draft, question_0_custom: "  " })).toBe(false)
})

test("one's own words read with the question they answer", () => {
  const values = {
    question_0_custom: "Teal",
    question_1: ["blue"],
    question_1_custom: "Green",
  }
  expect(summary(ASK, values)).toEqual([
    { id: "question_0", title: "Colour", value: "", own: "Teal" },
    { id: "question_1", title: "Also", value: "Blue", own: "Green" },
  ])
  // The Harness gets each as it asked: the choice, and the words apart.
  expect(
    filled(ASK, {
      ...draftOf(ASK),
      question_1: ["blue"],
      question_1_custom: "Green",
    })
  ).toEqual({ question_1: ["blue"], question_1_custom: "Green" })
})

test("a side chat appends to the current answer and clears only an exclusive pick", () => {
  const field: Field = { ...FORM[0], other: "note" }
  const draft = { colour: "red", note: "Keep", count: "3" }
  expect(writeOwn(draft, field, "both", true)).toEqual({
    colour: "",
    note: "Keep both",
    count: "3",
  })
  expect(writeOwn(draft, field, "instead")).toEqual({
    colour: "",
    note: "instead",
    count: "3",
  })
  const many = { ...FORM[3], other: "note" }
  expect(writeOwn({ also: ["red"], note: "" }, many, "blue", true)).toEqual({
    also: ["red"],
    note: "blue",
  })
  expect(writeOwn(draft, FORM[0], "ignore", true)).toBe(draft)
})

test("a pick takes the place of the own words, and of several ticks one or unticks it", () => {
  const one = { ...FORM[0]!, other: "note" }
  const draft = { colour: "red", note: "neither" }
  expect(pickIn(draft, one, "blue")).toEqual({ colour: "blue", note: "" })
  const many: Field = {
    ...one,
    input: { kind: "choices", choices: colours, default: [] },
  }
  const ticked = pickIn({ colour: ["red"], note: "and it" }, many, "blue")
  expect(ticked).toEqual({ colour: ["red", "blue"], note: "and it" })
  expect(pickIn(ticked, many, "red").colour).toEqual(["blue"])
})

test("a draft goes only to plain words, including a choice's paired field", () => {
  const [choice, note, number] = FORM
  const paired = { ...choice, other: note.id }
  expect(takesDraft(FORM, note)).toBe(true)
  expect(writeOwn({ note: "Keep" }, note, "this", true)).toEqual({
    note: "Keep this",
  })
  expect(takesDraft(FORM, paired)).toBe(true)
  for (const field of [undefined, choice, number, { ...note, secret: true }])
    expect(takesDraft(FORM, field)).toBe(false)
  expect(takesDraft([{ ...note, secret: true }], paired)).toBe(false)
  expect(takesDraft([], paired)).toBe(false)
  expect(
    takesDraft(FORM, { ...note, input: { kind: "text", format: "email" } })
  ).toBe(false)
})

const ask = (over: Partial<Field>): Field => ({
  ...(FORM[0] as Field),
  ...over,
})

test("a card finds the question where each Harness puts it, and hides no field's name", () => {
  // Claude Code: one asks in the form's title, several in descriptions.
  expect(asksOf("Pick a colour.", ask({}))).toEqual({ name: "Colour" })
  expect(
    asksOf(
      "Please answer the following questions.",
      ask({ description: "Pick a colour." })
    )
  ).toEqual({ question: "Pick a colour.", name: "Colour" })
  // Codex: in the field's title, its short one after it.
  expect(
    asksOf(
      "Codex needs your input to continue.",
      ask({ title: "Which database?", description: "Database" })
    )
  ).toEqual({ question: "Which database?", name: "Database" })
  // One with no title of its own asks in what it has.
  expect(
    asksOf(
      "Codex needs your input to continue.",
      ask({ title: "colour", description: "Which database?" })
    )
  ).toEqual({ question: "Which database?" })
  // Claude Code's one question: the title asks, and the name says no more.
  const one = ask({ id: "question_0" })
  expect(asksOf("Which colour?", one)).toEqual({ name: "Colour", said: true })
  expect(asksOf("Pick a colour.", one)).toEqual({ name: "Colour" })
  // Another form's name may say what its title does not.
  expect(asksOf("Paint now?", ask({}))).toEqual({ name: "Colour" })
  // Another form: a name and its help, which may ask and is help still.
  expect(asksOf("Paint", ask({ description: "Not sure? Pick red." }))).toEqual({
    name: "Colour",
    help: "Not sure? Pick red.",
  })
  // One its Harness gave no title is named by its id, and Banda's own
  // `ask` gives its one none.
  expect(asksOf("Set up", ask({ title: "colour" }))).toEqual({
    name: "colour",
  })
  expect(asksOf("Pick one", ask({ title: "" }))).toEqual({})
})
