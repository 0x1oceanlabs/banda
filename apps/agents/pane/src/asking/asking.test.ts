import type { Choice, Decision, Item } from "@banda/contract/agents"
import { expect, test } from "vitest"
import {
  aboutWords,
  aboutOf,
  answersOf,
  beforeLine,
  choiceAt,
  foldedOf,
  headline,
  holdsOf,
  keyAnswer,
  leadOf,
  named,
  plain,
  type Press,
  wordsOf,
} from "./asking"
import { agent, subagent } from "../testing"
import { askerOf } from "../thread/subagents"
import type { Asked, QuestionBody } from "../thread/state"

const choice = (id: string, allows: boolean, always = false): Choice => ({
  id,
  name: id,
  allows,
  always,
})

/** As Claude Code asks before it runs a command. */
const PERMISSION: Choice[] = [
  choice("allow", true),
  choice("always", true, true),
  choice("deny", false),
]

const question = (over: Partial<QuestionBody> = {}): QuestionBody => ({
  kind: "question",
  title: "`pnpm test --filter look`",
  choices: PERMISSION,
  state: "open",
  ...over,
})

const item = (id: string, body: Item["body"], turn = "t"): Item => ({
  id,
  turn,
  author: agent,
  at: 0,
  body,
})

const call = (
  id: string,
  title: string,
  tool = "execute",
  status = "pending"
) =>
  item(id, { kind: "tool", title, tool, status, content: [] } as Item["body"])

test("a title loses markdown's code marks", () => {
  expect(plain("`pnpm test`")).toBe("pnpm test")
  expect(plain("Run ``a`b`` now")).toBe("Run ab now")
})

test("a command with backticks in it is named whole, inside its longer fence", () => {
  expect(named("Run command `` echo `date` ``")).toBe("echo `date`")
  expect(named("Run command `ls -la`")).toBe("ls -la")
  expect(named("Run command")).toBe("Run command")
})

test("a title's line keeps its code whole: `rm *.txt` is no emphasis", () => {
  expect(headline("Run command `rm *.txt`")).toBe("Run command rm *.txt")
  expect(headline("Run command `python -m __main__`")).toBe(
    "Run command python -m __main__"
  )
  expect(headline("Run command `` echo `date` ``")).toBe(
    "Run command echo `date`"
  )
  expect(headline("**Which** branch?")).toBe("Which branch?")
})

test("a permission says in words what it allows, the command apart", () => {
  expect(wordsOf(question(), "execute", "Claude Code")).toEqual({
    words: "Allow Claude Code to run a command?",
    detail: "pnpm test --filter look",
  })
  expect(wordsOf(question({ title: "Edit `a.ts`" }), "edit", "Codex")).toEqual({
    words: "Allow Codex to edit a file?",
    detail: "a.ts",
  })
  // A title in words around the command keeps only the command apart.
  expect(
    wordsOf(
      question({
        title: "Allow Claude Code to run `pnpm test --filter look`?",
      }),
      "execute",
      "Claude Code"
    ).detail
  ).toBe("pnpm test --filter look")
})

test("a Question about no known tool, a form or a plan asks in its words", () => {
  expect(wordsOf(question(), undefined, "Claude Code")).toEqual({
    words: "pnpm test --filter look",
  })
  expect(wordsOf(question(), "think", "Claude Code").detail).toBeUndefined()
  const form = question({ title: "Which branch?", form: [] })
  expect(wordsOf(form, "execute", "Codex")).toEqual({ words: "Which branch?" })
  const plan = question({ title: "Approve Plan", plan: "# Plan" })
  expect(wordsOf(plan, "other", "Claude Code")).toEqual({
    words: "Approve Plan",
  })
})

test("a Question is about the call of its turn with its title, or the last that waits", () => {
  const asked = (title: string, turn = "t") =>
    item("q", question({ title }), turn) as Asked
  const items = [
    call("a", "`pnpm test`", "execute", "done"),
    call("b", "Edit a.ts", "edit"),
    call("c", "Read b.ts", "read", "done"),
  ]
  expect(aboutOf([...items, asked("pnpm test")], asked("pnpm test"))).toBe(
    "execute"
  )
  expect(aboutOf([...items, asked("Write it")], asked("Write it"))).toBe("edit")
  // Not a call of another turn, nor one after it.
  const other = asked("pnpm test", "u")
  expect(aboutOf([...items, other], other)).toBeUndefined()
  const later = asked("Later")
  expect(aboutOf([later, call("d", "Later", "fetch")], later)).toBeUndefined()
})

test("a sub-agent's question names who asks and what its call would do", () => {
  const reviewer = subagent("l", { title: "Review", role: "Reviewer" })
  expect(askerOf("l", [reviewer])).toBe("Reviewer")
  // An Agent's own, or one the Thread has not heard of, names no one.
  expect(askerOf(undefined, [reviewer])).toBeUndefined()
  expect(askerOf("m", [reviewer])).toBeUndefined()
  // Its title in mono, whatever the Agent would have said of a call: a
  // lone command is both, so the drawer draws it once.
  const asked = question({ title: "pnpm vitest", sub: "l" })
  expect(wordsOf(asked, undefined, "Claude")).toEqual({
    words: "pnpm vitest",
    detail: "pnpm vitest",
  })
  expect(
    wordsOf(
      question({ title: "May I run `pnpm vitest`?", sub: "l" }),
      undefined,
      "Claude"
    )
  ).toEqual({ words: "May I run pnpm vitest?", detail: "pnpm vitest" })
  // A form or a plan asks in its own words, as the Agent's do.
  const form = question({ title: "Which colour?", sub: "l", form: [] })
  expect(wordsOf(form, undefined, "Claude")).toEqual({ words: "Which colour?" })
})

test("a sub-agent's Question is about none of the Agent's calls", () => {
  // Its own calls are in its lane, which the Thread does not hold.
  const lanes = item("q", question({ title: "Edit a.ts", sub: "l" })) as Asked
  const items = [call("a", "Edit a.ts", "edit"), lanes]
  expect(aboutOf(items, lanes)).toBeUndefined()
  const pending = item("q", question({ sub: "l" })) as Asked
  expect(aboutOf([call("b", "Read b.ts", "read"), pending], pending)).toBe(
    undefined
  )
})

test("the answers: no once with Esc, the first that allows once the main, the kept under More", () => {
  expect(answersOf(PERMISSION)).toEqual({
    decline: PERMISSION[2],
    main: PERMISSION[0],
    others: [],
    kept: [PERMISSION[1]],
  })
  const more = [
    choice("a", true),
    choice("e", true),
    choice("s", true, true),
    choice("d", false),
  ]
  expect(answersOf(more)).toMatchObject({
    decline: more[3],
    main: more[0],
    others: [more[1]],
    kept: [more[2]],
  })
  expect(answersOf([choice("x", true, true)])).toMatchObject({
    decline: undefined,
    main: undefined,
  })
})

test("keys 1 to 9 pick the choices in the Harness's order", () => {
  expect(choiceAt(PERMISSION, "2")).toBe(PERMISSION[1])
  expect(choiceAt(PERMISSION, "4")).toBeUndefined()
  expect(choiceAt(PERMISSION, "0")).toBeUndefined()
  expect(choiceAt(PERMISSION, "Enter")).toBeUndefined()
})

test("an answered permission folds to what was allowed or declined", () => {
  const answered = (answer: string) =>
    foldedOf(question({ state: "answered", answer })).text
  expect(answered("allow")).toBe("Allowed: pnpm test --filter look")
  expect(answered("always")).toBe("Always allowed: pnpm test --filter look")
  expect(answered("deny")).toBe("Declined: pnpm test --filter look")
  expect(foldedOf(question({ state: "closed" }))).toEqual({
    kind: "closed",
    text: "No longer asked: pnpm test --filter look",
  })
})

test("a choice among more, or a plan's, folds to the choice", () => {
  const branches = question({
    title: "Which branch?",
    choices: [
      choice("main", true),
      choice("release", true),
      choice("no", false),
    ],
    state: "answered",
    answer: "release",
  })
  expect(foldedOf(branches).text).toBe("You chose: release")
  const plan = question({
    title: "Approve Plan",
    plan: "# Plan",
    choices: [choice("Yes", true), choice("No", false)],
    state: "answered",
    answer: "Yes",
  })
  expect(foldedOf(plan).text).toBe("You chose: Yes")
})

test("an App's question asks in its own words, and folds to its answer and them", () => {
  // As the browser asks of a site in a machine's tab: none of its answers
  // is under More.
  const choices = [
    { id: "once", name: "Once", allows: true, always: false },
    { id: "always", name: "Always", allows: true, always: false },
    { id: "deny", name: "Deny", allows: false, always: false },
  ]
  const title = "Let this Task use github.com in its browser on arc?"
  const asked = question({ title, choices, app: "browser", note: "Once…" })
  // Whatever call its turn made before, it is not about that.
  expect(wordsOf(asked, "execute", "Claude Code")).toEqual({ words: title })
  const [once, always, deny] = choices
  expect(answersOf(choices)).toEqual({
    main: once,
    decline: deny,
    others: [always],
    kept: [],
  })
  const folded = (answer: string) =>
    foldedOf({ ...asked, state: "answered", answer })
  expect(folded("once")).toEqual({ kind: "chose", text: `Once: ${title}` })
  expect(folded("always").text).toBe(`Always: ${title}`)
  expect(folded("deny")).toEqual({ kind: "declined", text: `Deny: ${title}` })
  expect(foldedOf({ ...asked, state: "closed" }).text).toBe(
    `No longer asked: ${title}`
  )
})

test("an answered form folds to its title, its answers opening from it", () => {
  const form = question({
    title: "How should the PR be opened?",
    choices: [choice("submit", true), choice("skip", false)],
    form: [
      {
        id: "base",
        title: "Base branch",
        required: true,
        secret: false,
        input: {
          kind: "choice",
          choices: [{ value: "main", name: "main" }],
        },
      },
    ],
    state: "answered",
    answer: "submit",
  })
  // One question says its answer at once.
  expect(foldedOf({ ...form, values: { base: "main" } })).toEqual({
    kind: "chose",
    text: "Chose main · How should the PR be opened?",
    values: [{ id: "base", title: "Base branch", value: "main" }],
  })
  // A choice that says what it looks like comes with the line.
  const seen = { value: "main", name: "main", preview: "![main](/m.png)" }
  const looks = [
    {
      ...form.form![0],
      input: {
        kind: "choice" as const,
        choices: [seen, { value: "dev", name: "dev" }],
      },
    },
  ]
  expect(
    foldedOf({ ...form, form: looks, values: { base: "main" } }).chosen
  ).toEqual(seen)
  expect(
    foldedOf({ ...form, form: looks, values: { base: "dev" } }).chosen
  ).toBeUndefined()
  // One ticked of several is the one chosen too; two are not one.
  const ticked = [
    {
      ...form.form![0],
      input: {
        kind: "choices" as const,
        choices: looks[0].input.choices,
        default: [],
      },
    },
  ]
  expect(
    foldedOf({ ...form, form: ticked, values: { base: ["main"] } }).chosen
  ).toEqual(seen)
  expect(
    foldedOf({ ...form, form: ticked, values: { base: ["main", "dev"] } })
      .chosen
  ).toBeUndefined()
  // Several say only that they were answered.
  const two = [...form.form!, { ...form.form![0], id: "head", title: "Head" }]
  expect(
    foldedOf({ ...form, form: two, values: { base: "main", head: "main" } })
      .text
  ).toBe("Answered: How should the PR be opened?")
  // What was typed stays behind the line: it may be a secret.
  const typed = [
    {
      ...form.form![0],
      title: "Token",
      secret: true,
      input: { kind: "text" as const },
    },
  ]
  expect(
    foldedOf({ ...form, form: typed, values: { base: "sk-live-1" } }).text
  ).toBe("Answered: How should the PR be opened?")
  // Asked in more than a line, it is named by its first.
  expect(
    foldedOf({
      ...form,
      title: "Which one?\n\n![the mock](/shots/mock.png)",
      values: { base: "main" },
    }).text
  ).toBe("Chose main · Which one?")
  expect(foldedOf({ ...form, values: {} }).text).toBe(
    "Answered: How should the PR be opened? · nothing filled in"
  )
  expect(foldedOf({ ...form, answer: "skip" })).toEqual({
    kind: "skipped",
    text: "Skipped: How should the PR be opened?",
  })
})

const press = (over: Partial<Press>): Press => ({
  key: "Enter",
  mods: false,
  composing: false,
  taken: false,
  on: "other",
  written: false,
  ...over,
})

test("Enter gives the main answer from the empty composer or a place that takes no keys", () => {
  // The composer takes every Enter, sending nothing when nothing is
  // written.
  expect(keyAnswer(press({ on: "composer", taken: true }))).toBe("main")
  expect(keyAnswer(press({ on: "other" }))).toBe("main")
})

test("Enter stays with a message written, a field, a control, or what took it", () => {
  expect(
    keyAnswer(press({ on: "composer", taken: true, written: true }))
  ).toBeUndefined()
  expect(keyAnswer(press({ on: "field" }))).toBeUndefined()
  expect(keyAnswer(press({ on: "control" }))).toBeUndefined()
  expect(keyAnswer(press({ taken: true }))).toBeUndefined()
  expect(keyAnswer(press({ mods: true }))).toBeUndefined()
  expect(keyAnswer(press({ composing: true }))).toBeUndefined()
})

test("Esc says no from anywhere in the Pane but what took it", () => {
  const esc = (over: Partial<Press>) =>
    keyAnswer(press({ key: "Escape", ...over }))
  expect(esc({ on: "composer", written: true, taken: true })).toBe("decline")
  expect(esc({ on: "field" })).toBe("decline")
  expect(esc({ on: "control" })).toBe("decline")
  expect(esc({ on: "other" })).toBe("decline")
  // A menu, the find bar, a queued message being edited.
  expect(esc({ on: "field", taken: true })).toBeUndefined()
  expect(esc({ mods: true })).toBeUndefined()
  expect(esc({ composing: true })).toBeUndefined()
})

test("other keys answer nothing from the Pane", () => {
  expect(keyAnswer(press({ key: "1" }))).toBeUndefined()
  expect(keyAnswer(press({ key: "a", on: "composer" }))).toBeUndefined()
})

test("the Question to start a Crew waits and folds as the Crew, not Claude's tool for it (ADR 0103, decision 30)", () => {
  const start = {
    title: "audit-routes",
    phases: [{ index: 1, title: "Scan" }],
    script: "export const meta = {}",
  }
  const question: QuestionBody = {
    kind: "question",
    title: "Workflow",
    choices: [
      { id: "yes", name: "Yes", allows: true, always: false },
      {
        id: "always",
        name: "Yes, and don't ask again",
        allows: true,
        always: true,
      },
      { id: "no", name: "No", allows: false, always: false },
    ],
    state: "answered",
    answer: "yes",
    start,
  }
  expect(aboutWords(question)).toBe("Crew audit-routes")
  expect(foldedOf(question)).toEqual({
    kind: "allowed",
    text: "Allowed: Crew audit-routes",
  })
  expect(foldedOf({ ...question, answer: "no" }).text).toBe(
    "Declined: Crew audit-routes"
  )
})

test("an answered move says how many of its Tasks the Person ticked (#2866)", () => {
  const form = [
    {
      id: "tasks",
      title: "Tasks",
      required: true,
      secret: false,
      input: {
        kind: "choices" as const,
        choices: [
          { value: "a", name: "A" },
          { value: "b", name: "B" },
        ],
        default: ["a", "b"],
      },
    },
  ]
  const move = (answer: string, values?: QuestionBody["values"]) =>
    foldedOf(
      question({
        title: "Move 2 Tasks from C1 to C2?",
        state: "answered",
        answer,
        form,
        values,
        moves_to: "c2",
      })
    )
  expect(move("move", { tasks: ["b"] })).toEqual({
    kind: "chose",
    text: "Yes, 1 of 2 · Move 2 Tasks from C1 to C2?",
  })
  expect(move("no")).toEqual({
    kind: "declined",
    text: "No: Move 2 Tasks from C1 to C2?",
  })
})

test("what a Question is about folds to its first words, without marks", () => {
  const about = [
    "## The pricing section",
    "",
    "Both layouts ran for a **week**, on half of the visitors each.",
    "B sells more on `phones`.",
    "",
    "| | A | B |",
    "|---|---|---|",
    "| phone | 2.1 | 3.4 |",
    "",
    "![both](/home/me/shots/pricing.png)",
  ].join("\n")
  // The words under a heading, not the heading; a heading alone says
  // itself.
  expect(leadOf(about)).toBe(
    "Both layouts ran for a week, on half of the visitors each. B sells more on phones."
  )
  expect(leadOf("## The pricing section\n\n| a |\n|---|")).toBe(
    "The pricing section"
  )
  expect(holdsOf(about)).toEqual(["a table", "a picture"])
})

test("a table, a picture or a diagram first is no words: the first words after it are", () => {
  const about = [
    "![both](/a.png)",
    "| a | b |",
    "|---|---|",
    "```mermaid",
    "flowchart LR",
    "  a --> b",
    "```",
    "Two roads, one owner.",
  ].join("\n")
  expect(leadOf(about)).toBe("Two roads, one owner.")
  expect(holdsOf(about)).toEqual(["a table", "a picture", "a diagram"])
  expect(leadOf("| a |\n|---|")).toBe("")
  expect(holdsOf("Only words, with a - dash and a | bar.")).toEqual([])
  // A rule and a bar on the next line are no table, however long.
  expect(holdsOf(`${"-".repeat(20_000)}\n| a bar`)).toEqual([])
  expect(holdsOf("a | b\n--- | ---")).toEqual(["a table"])
})

test("an issue's number starts words, and a link reads as its words", () => {
  expect(
    leadOf("#3409 is built both ways; pick one.\n\nDetails: A is cheaper.")
  ).toBe("#3409 is built both ways; pick one.")
  expect(
    leadOf("See [the note](https://example.com/n) ![both](/a.png) first.")
  ).toBe("See the note first.")
})

/** A decision as `agents.decisions` reads it, answered "Merge". */
const decided = (more: Partial<Decision> = {}): Decision => ({
  task: "01a2",
  task_title: "Release notes",
  item: "a",
  title: "Merge it?",
  answers: ["Merge", "Wait"],
  state: "answered",
  answer: "Merge",
  answered: 2,
  asked: 1,
  ...more,
})

test("what was answered before says the answer, the Person's words or a skip, and where", () => {
  expect(beforeLine(decided())).toBe("Answered before in Release notes: Merge")
  const both = decided({ words: "after the release\nand tell Anna" })
  expect(beforeLine(both)).toBe(
    "Answered before in Release notes: Merge, “after the release”"
  )
  const own = decided({ answer: undefined, words: "not yet" })
  expect(beforeLine(own)).toBe("Answered before in Release notes: “not yet”")
  const skipped = decided({ answer: undefined, task_title: "" })
  expect(beforeLine(skipped)).toBe("Answered before in a Task: skipped")
})
