import type { Choice, Decision, Item } from "@banda/contract/agents"
import { expect, test } from "vitest"
import {
  aboutWords,
  aboutOf,
  answersOf,
  beforeLine,
  choiceAt,
  answeredOf,
  headline,
  holdsOf,
  isPicture,
  keyAnswer,
  leadOf,
  named,
  pageName,
  plain,
  type Press,
  topicOf,
  wordsOf,
} from "./asking"
import { agent, subagent } from "../testing"
import { askerOf } from "../thread/subagents"
import type { Asked, QuestionBody } from "../thread/asks"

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

test("the side chat shows public choices and prose, never private answers, defaults or permission actions", () => {
  const field = {
    id: "layout",
    title: "Layout",
    required: true,
    secret: false,
    input: {
      kind: "choice" as const,
      choices: [{ name: "Keep both", value: "private" }],
      default: "private",
    },
  }
  const card = question({
    title: "Which layout stays?",
    about:
      "Read the [guide](file:///private).\n\n![image](file:///private.png)",
    form: [
      field,
      {
        ...field,
        id: "hidden",
        secret: true,
        input: { ...field.input, choices: [{ name: "private", value: "no" }] },
      },
      {
        ...field,
        id: "memo",
        input: { kind: "text", default: "private" },
        secret: true,
      },
    ],
    values: { layout: "private" },
  })
  const topic = topicOf(card, card.title)
  expect(topic).toMatchObject({
    title: "Which layout stays?",
    about: "Read the guide.",
    choices: ["Keep both"],
    permission: false,
  })
  expect(JSON.stringify(topic)).not.toContain("private")
  expect(topicOf(question(), "Allow a command?", "pnpm test")).toMatchObject({
    permission: true,
    detail: "pnpm test",
    choices: [],
  })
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

test("an answered permission is a line of what was allowed or declined, under what it was about (#3439)", () => {
  const answered = (answer: string) =>
    answeredOf(question({ state: "answered", answer }))
  expect(answered("allow")).toEqual({
    kind: "allowed",
    asked: "pnpm test --filter look",
    decided: "Allowed",
  })
  expect(answered("always").decided).toBe("Always allowed")
  expect(answered("deny")).toEqual({
    kind: "declined",
    asked: "pnpm test --filter look",
    decided: "Declined",
  })
  expect(answeredOf(question({ state: "closed" }))).toMatchObject({
    kind: "closed",
    decided: "No longer asked",
  })
})

test("a choice among more, or a plan's, says the choice taken, every choice to open, and the Person's own words in quotes (#3439)", () => {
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
  expect(answeredOf(branches)).toEqual({
    kind: "chose",
    asked: "Which branch?",
    decided: "release",
    choices: [
      { name: "main", taken: false },
      { name: "release", taken: true },
      { name: "no", taken: false },
    ],
  })
  expect(answeredOf({ ...branches, answer: "the hotfix one" })).toMatchObject({
    kind: "own",
    decided: "“the hotfix one”",
  })
  const plan = question({
    title: "Approve Plan",
    plan: "# Plan",
    choices: [choice("Yes", true), choice("No", false)],
    state: "answered",
    answer: "Yes",
  })
  expect(answeredOf(plan)).toMatchObject({ kind: "chose", decided: "Yes" })
})

test("an App's question says its own answer, and a hand-off to another Harness is a move (#3439)", () => {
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
  const answered = (answer: string) =>
    answeredOf({ ...asked, state: "answered", answer })
  expect(answered("once")).toMatchObject({
    kind: "chose",
    asked: title,
    decided: "Once",
  })
  expect(answered("deny")).toMatchObject({ kind: "declined", decided: "Deny" })
  const handoff = question({
    title: "Move to Codex?",
    choices: [choice("Move", true), choice("No", false)],
    app: "agents.switch",
    state: "answered",
  })
  expect(answeredOf({ ...handoff, answer: "Move" })).toEqual({
    kind: "moved",
    asked: "Move to Codex?",
    decided: "Allowed",
  })
  expect(answeredOf({ ...handoff, answer: "No" })).toMatchObject({
    kind: "refused",
    decided: "Refused",
  })
})

test("an answered form says what was taken, with its line and the Agent's recommendation; own words in quotes; a secret never (#3439)", () => {
  const form = question({
    app: "agents.asks",
    title: "Count seats, or machines?",
    choices: [choice("submit", true), choice("skip", false)],
    form: [
      {
        id: "count",
        title: "Count",
        required: true,
        secret: false,
        other: "words",
        input: {
          kind: "choice",
          default: "seat",
          choices: [
            {
              value: "seat",
              name: "Per seat",
              description: "Servers are free up to 50",
            },
            { value: "machine", name: "Per machine" },
          ],
        },
      },
    ],
    state: "answered",
    answer: "submit",
  })
  expect(answeredOf({ ...form, values: { count: "seat" } })).toEqual({
    kind: "chose",
    asked: "Count seats, or machines?",
    decided: "Per seat",
    sub: "Servers are free up to 50",
    choices: [
      {
        name: "Per seat",
        sub: "Servers are free up to 50",
        taken: true,
        pick: true,
      },
      { name: "Per machine", taken: false },
    ],
  })
  // A Harness's form default alone is no recommendation.
  expect(
    answeredOf({ ...form, app: undefined, values: { count: "seat" } })
      .choices?.[0]
  ).not.toHaveProperty("pick")
  // In their own words, in place of a choice.
  expect(answeredOf({ ...form, values: { words: "Crew" } })).toMatchObject({
    kind: "own",
    decided: "“Crew”",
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
    answeredOf({ ...form, form: looks, values: { count: "main" } }).chosen
  ).toEqual(seen)
  expect(
    answeredOf({ ...form, form: looks, values: { count: "dev" } }).chosen
  ).toBeUndefined()
  // Several say each answer; a secret's words never show on the line.
  const token = {
    ...form.form![0],
    id: "token",
    title: "Token",
    secret: true,
    other: undefined,
    input: { kind: "text" as const },
  }
  const two = answeredOf({
    ...form,
    form: [...looks, token],
    values: { count: "main", token: "sk-live-1" },
  })
  expect(two.decided).toBe("main")
  expect(JSON.stringify(two.values)).not.toContain("sk-live-1")
  const secret = answeredOf({
    ...form,
    form: [token],
    values: { token: "sk-live-1" },
  })
  expect(secret.decided).toBe("Answered")
  expect(JSON.stringify(secret)).not.toContain("sk-live-1")
  // What was asked is its first line, without markdown's marks.
  expect(
    answeredOf({ ...form, title: "Which colour for `sea.css`?\n\nMore." }).asked
  ).toBe("Which colour for sea.css?")
  expect(answeredOf({ ...form, values: {} })).toMatchObject({
    kind: "skipped",
    decided: "Nothing filled in",
  })
  expect(answeredOf({ ...form, answer: "skip" })).toMatchObject({
    kind: "skipped",
    decided: "Skipped",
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

test("a number in the empty composer goes to the Question, and is the Person's own anywhere else (#5759)", () => {
  const two = (over: Partial<Press>) =>
    keyAnswer(press({ key: "2", on: "composer", ...over }))
  expect(two({})).toEqual({ number: "2" })
  expect(two({ written: true })).toBeUndefined()
  expect(two({ mods: true })).toBeUndefined()
  expect(two({ composing: true })).toBeUndefined()
  // A menu of the composer's.
  expect(two({ taken: true })).toBeUndefined()
  expect(two({ on: "field" })).toBeUndefined()
  expect(two({ key: "0" })).toBeUndefined()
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
  expect(answeredOf(question)).toEqual({
    kind: "allowed",
    asked: "Crew audit-routes",
    decided: "Allowed",
  })
  expect(answeredOf({ ...question, answer: "no" }).decided).toBe("Declined")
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
    answeredOf(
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
    kind: "moved",
    asked: "Move 2 Tasks from C1 to C2?",
    decided: "Allowed",
    sub: "1 of 2 Tasks",
  })
  expect(move("no")).toEqual({
    kind: "refused",
    asked: "Move 2 Tasks from C1 to C2?",
    decided: "Refused",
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
  expect(holdsOf(about)).toEqual(["Table", "Picture"])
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
  expect(holdsOf(about)).toEqual(["Table", "Picture", "Diagram"])
  expect(leadOf("| a |\n|---|")).toBe("")
  expect(holdsOf("Only words, with a - dash and a | bar.")).toEqual([])
  // A rule and a bar on the next line are no table, however long.
  expect(holdsOf(`${"-".repeat(20_000)}\n| a bar`)).toEqual([])
  expect(holdsOf("a | b\n--- | ---")).toEqual(["Table"])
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

test("a page is named by its repository and number", () => {
  const pull = "https://github.com/o/r/pull/8"
  expect(pageName(pull)).toBe("o/r#8")
  expect(pageName("https://github.com/o/r/issues/12")).toBe("o/r#12")
  expect(pageName("https://example.com/x")).toBe("https://example.com/x")
})

test("one picture alone is a picture, and what plays is none", () => {
  expect(isPicture(" ![the bar](/shots/bar.png)\n")).toBe(true)
  expect(isPicture("![](https://example.com/a?b=1)")).toBe(true)
  expect(isPicture("![demo](demo.mp4)")).toBe(false)
  expect(isPicture("See ![the bar](/shots/bar.png)")).toBe(false)
})
