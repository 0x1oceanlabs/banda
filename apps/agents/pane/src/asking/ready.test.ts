/** What of a Question the Banda menu answers there. */
import type { Choice, Field } from "@banda/contract/agents"
import { expect, test } from "vitest"
import type { QuestionBody } from "../thread/asks"
import { glanceOf, readyOf } from "./ready"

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
    question({ choices: [yesNo[0], choice("always", true, true), yesNo[1]] })
  )
  expect(ready?.answers).toEqual([
    { id: "yes", number: 1, name: "yes", reply: { choice: "yes" } },
    { id: "no", number: 3, name: "no", reply: { choice: "no" } },
  ])
  expect(ready?.own).toBeUndefined()
})

test("one that allows only for good is answered in its Task, not by its No alone", () => {
  const good = choice("always", true, true)
  for (const choices of [
    [good, choice("no", false)],
    [good, choice("never", false, true)],
  ])
    expect(readyOf(question({ choices }))).toBeUndefined()
})

test("one question of choices goes by its field, the Agent's own pick marked, or by the Person's words", () => {
  const ready = readyOf(question({ form: [colour, own], app: "agents.asks" }))
  expect(ready?.answers).toEqual([
    {
      id: "red",
      number: 1,
      name: "Red",
      about: "Warm",
      recommended: true,
      reply: { choice: "yes", values: { colour: "red" } },
    },
    {
      id: "blue",
      number: 2,
      name: "Blue",
      reply: { choice: "yes", values: { colour: "blue" } },
    },
  ])
  expect(ready?.own?.("Green")).toEqual({
    choice: "yes",
    values: { own: "Green" },
  })
  expect(() => ready?.own?.("Purple")).toThrow("At most 5 characters.")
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

test("it asks by its field where its own title says nothing", () => {
  const ready = readyOf(
    question({
      title: "Please answer the following questions.",
      form: [
        { ...colour, description: "Which colour for the **marks**?" },
        own,
      ],
    })
  )
  expect(ready?.title).toBe("Which colour for the marks?")
  // Else the field's name and help are part of what it is about.
  const named = question({
    form: [{ ...colour, description: "For good." }, own],
  })
  expect(readyOf(named)).toMatchObject({
    title: "Merge it?",
    about: "Colour\nFor good.",
  })
})

test("what it is about is read here whole, where it is short plain words", () => {
  expect(readyOf(question({ note: "It costs `5 €`." }))?.about).toBe(
    "It costs 5 €."
  )
  expect(
    glanceOf("Two PRs,\nboth **green**.\n\n- the menu\n- the bar\n\n1. now")
  ).toBe("Two PRs, both green.\n• the menu\n• the bar\n1. now")
  const four = "word ".repeat(70)
  expect(glanceOf(four)).toBe(four.trim())
})

test.each([
  ["more than four lines", "word ".repeat(75)],
  ["a list of five", "- a\n- b\n- c\n- d\n- e"],
  ["a picture", "See ![it](/a.png)"],
  ["a table", "| a | b |\n|---|---|\n| 1 | 2 |"],
  ["a table with no line at its edge", "a | b\n--- | ---\n1 | 2"],
  ["a diagram", "```mermaid\ngraph TD\n```"],
  ["code", "Run:\n\n```sh\nrm -rf dist\n```"],
  ["code set in", "Run:\n\n    rm -rf dist"],
  ["a formula", "$$\nx^2\n$$"],
  ["a heading", "## Why\n\nIt is due."],
  ["a link", "As [the plan](https://a.b) says."],
])("one about %s is answered in its Task", (_, about) => {
  expect(readyOf(question({ about }))).toBeUndefined()
})

test("a command one allows keeps every character, and so does a mark with no other end", () => {
  // A permission's title may be the command itself: it is shown as it came.
  for (const title of [
    "rm -rf **/dist/**",
    "echo `date`",
    "git rm *.log*",
    "Run ``rm `cat list` ``",
  ])
    expect(readyOf(question({ title }))?.title).toBe(title)
  const title = "Delete **all** of `*.log*`?"
  expect(readyOf(question({ title, app: "agents.asks" }))?.title).toBe(
    "Delete all of *.log*?"
  )
  const about = "Delete all *.log files in __pycache__ and 5 * 3 * 2"
  expect(glanceOf(about)).toBe(about)
  expect(glanceOf("**All** of *them*, as `*.log`")).toBe(
    "All of them, as *.log"
  )
})

test("the page it decides is named, and its note stands with what it is about", () => {
  const on = "https://github.com/o/r/pull/12"
  expect(
    readyOf(question({ on, note: "Soon.", about: "Green." }))
  ).toMatchObject({ decides: "o/r#12", about: "Soon.\nGreen." })
})
