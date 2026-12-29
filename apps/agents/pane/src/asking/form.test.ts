import type { Field } from "@banda/contract/agents"
import { expect, test } from "vitest"
import {
  asked,
  asksOf,
  draftOf,
  filled,
  headOf,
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

test("a card draws the question, wherever its Harness puts it, and hides only a label", () => {
  // Claude Code: one asks in the form's title, several in descriptions.
  expect(asksOf("Which colour?", ask({}), true)).toEqual({ label: "Colour" })
  expect(
    asksOf(
      "Please answer the following questions.",
      ask({ description: "Pick a colour." }),
      false
    )
  ).toEqual({
    question: "Pick a colour.",
    label: "Colour",
  })
  // Codex: in the field's title, its label after it.
  expect(
    asksOf(
      "Codex needs your input to continue.",
      ask({ title: "Which database?", description: "Database" }),
      true
    )
  ).toEqual({ question: "Which database?", help: "Database" })
  // Another form: neither asks, and both stay in sight.
  const email = ask({
    title: "Email",
    description: "Only used for receipts",
    input: { kind: "text" } as Field["input"],
  })
  expect(asksOf("A few details", email, true)).toEqual({
    name: "Email",
    help: "Only used for receipts",
  })
  // Its help may ask, and is help still.
  const unsure = "Not sure? Pick red."
  expect(asksOf("Paint", ask({ description: unsure }), false)).toEqual({
    question: "Colour",
    help: unsure,
  })
  // A box to write in keeps its name, whatever its help or its lack of one.
  const help = "Where is it? See https://x.dev/keys?tab=api"
  expect(asksOf("Connect", { ...email, description: help }, true)).toEqual({
    name: "Email",
    help,
  })
  const slug = { ...email, id: "slug", title: "slug", description: undefined }
  expect(asksOf("Finish the setup", slug, true)).toEqual({ name: "slug" })
  // One asked with no question mark: its label stays, under it.
  expect(asksOf("Pick a colour.", ask({}), true)).toEqual({ name: "Colour" })
  // Banda's own `ask` gives no label, and the engine none its Harness did.
  expect(asksOf("Pick one", ask({ title: "" }), true)).toEqual({})
  expect(asksOf("Pick one", ask({ title: "colour" }), true)).toEqual({})
  // Among several nothing else names it.
  expect(asksOf("Pick one", ask({ title: "colour" }), false)).toEqual({
    question: "colour",
  })
})

test("a form's own title is the card's, or a quiet line, or nothing", () => {
  const colour = ask({ description: "Which colour?" })
  const drinks = ask({ id: "drinks", title: "Drinks" })
  expect(headOf("Which colour?", [ask({})])).toEqual({
    inForm: false,
    says: true,
  })
  expect(headOf("Set up the party", [colour, drinks])).toEqual({
    inForm: true,
    says: true,
  })
  expect(
    headOf("Please answer the following questions.", [colour, drinks])
  ).toEqual({ inForm: true, says: false })
})
