/**
 * A Question as the Person reads it (ADR 0058, decision 6): what it asks
 * in words with the command it is about apart, its answers and their keys,
 * and its line once answered (#3439). Pure, so plain tests cover it.
 */
import { placeIn } from "@banda/ui/lib/keys"
import type {
  Choice,
  Decision,
  Item,
  OptionChoice,
  ToolKind,
} from "@banda/contract/agents"
import { kindOf } from "@banda/ui/lib/media-kind"
import { CODE, firstLine, PICTURE } from "../entries/parts/messageText"
import { asked, type Said, summary } from "./form"
import { kept } from "../thread/kept"
import { rowsOf, tasksField } from "./switch-ask"
import { type Asked, byApp, byOther, type QuestionBody } from "../thread/asks"

/** A title without markdown's code marks: a Harness writes a command as
 * `` `pnpm test` ``. */
export function plain(title: string): string {
  return title.replace(/`+/g, "").trim()
}

/** Every picture in an Agent's words. */
const PICTURES = new RegExp(PICTURE, "g")
const ONE_PICTURE = new RegExp(`^${PICTURE.source}$`)

/** Whether an Agent's words are one picture and nothing else: a video or
 * a sound is written the same way, and is none. */
export function isPicture(words: string): boolean {
  const one = words.trim()
  const kind = kindOf(one.slice(0, -1))
  return ONE_PICTURE.test(one) && kind !== "video" && kind !== "audio"
}

/** A title in one line, for a row or a line of the Thread: an Agent may
 * ask in more than one, with a picture under its words, and the first
 * with words says what it asks, without markdown's marks. A command in it
 * is one line too. */
export function headline(title: string): string {
  const words = title
    .replace(PICTURES, "")
    .replace(new RegExp(CODE, "g"), (code) => code.replace(/\s+/g, " "))
  return firstLine(words) ?? plain(title)
}

/** The command or path a title names in code marks, else the title: a
 * permission's title may say it in words around it, "Allow Claude Code to
 * run `pnpm test`?". */
export function named(title: string): string {
  return title.match(CODE)?.[2]?.trim() || plain(title)
}

/** What a tool call does, as a permission asks for it. */
const ALLOWS: Partial<Record<ToolKind, string>> = {
  execute: "run a command",
  edit: "edit a file",
  delete: "delete a file",
  move: "move a file",
  read: "read a file",
  search: "search the files",
  fetch: "fetch a page",
}

/** What a Question asks in words, and the command or file it is about in
 * mono when it asks for a tool call: "Allow Claude Code to run a
 * command?", `pnpm test`. A sub-agent's says the command its call runs,
 * in mono, whoever asks; the drawer draws it once when that is all it
 * says (ADR 0103, decision 28). Any other asks in its own words, and so
 * does an App, whatever call its turn made before. */
export function wordsOf(
  question: QuestionBody,
  about: ToolKind | undefined,
  name: string
): { words: string; detail?: string } {
  const title = plain(question.title)
  if (question.form || question.plan !== undefined || byApp(question))
    return { words: title }
  if (byOther(question)) return { words: title, detail: named(question.title) }
  const words = about && allowsWords(name, about)
  return words ? { words, detail: named(question.title) } : { words: title }
}

/** What a yes to a call of kind `tool` lets `name` do; none where the kind
 * has no words. */
export function allowsWords(name: string, tool: ToolKind): string | undefined {
  const does = ALLOWS[tool]
  return does && `Allow ${name} to ${does}?`
}

/** What a Question that waits or was answered is about, in one line: the
 * command or file it names, or the Crew it asks to start, "Crew
 * audit-routes", not Claude's tool for it (ADR 0103, decision 30). */
export function aboutWords(question: QuestionBody): string {
  return question.start ? `Crew ${question.start.title}` : named(question.title)
}

/** What a Question that waits asks, in one line: its first words, or the
 * Crew it asks to start. */
export function waitsFor(question: QuestionBody): string {
  return question.start ? aboutWords(question) : headline(question.title)
}

/** What a side chat can show of a card. Leave out secret fields, values,
 * defaults, and the fields for a Person's own words. Permission choices
 * stay on the card. Group choices by field on a multi-page form. */
export function topicOf(body: QuestionBody, words: string, detail?: string) {
  const fields = asked(body.form ?? []).filter((field) => !field.secret)
  const choices = fields.flatMap(({ input, title }) => {
    if (input.kind !== "choice" && input.kind !== "choices") return []
    const names = input.choices.map(({ name }) => name)
    return fields.length > 1
      ? [`${headline(title)} · ${names.join(", ")}`]
      : names
  })
  return {
    title: body.form ? waitsFor(body) : words,
    about: body.about && leadOf(body.about),
    detail: detail !== words ? detail : undefined,
    permission: !body.form && body.plan === undefined && !body.start,
    choices,
  }
}

/** The kind of tool call Question `asked` asks about: the call of its turn
 * with its title, or else the last that waits. A sub-agent's asks about
 * none of the Agent's calls: its own are in its lane. */
export function aboutOf(items: Item[], asked: Asked): ToolKind | undefined {
  if (byOther(asked.body)) return undefined
  const at = items.findIndex((item) => item.id === asked.id)
  const calls = items
    .slice(0, at < 0 ? items.length : at)
    .flatMap((item) =>
      item.turn === asked.turn && item.body.kind === "tool" ? [item.body] : []
    )
  const title = plain(asked.body.title)
  const named = calls.findLast((call) => plain(call.title) === title)
  return (named ?? calls.findLast((call) => call.status === "pending"))?.tool
}

/** A line of markdown, its pictures cut, that is no words to read at a
 * glance: a table's row, a fence, a rule, a formula's mark, or nothing. */
const wordless = (line: string): boolean =>
  line === "" || /^(\||```|~~~|\$\$|-{3,}$|={3,}$)/.test(line)

/** What a Question is about as it comes, folded (ADR 0191): its first
 * paragraph of words, in one run without markdown's marks, or its heading
 * when it says no more. What it holds besides is behind "Show full context". */
export function leadOf(about: string): string {
  // A picture is behind "Show full context", among words too.
  const lines = about
    .split("\n")
    .map((line) => line.replace(PICTURES, "").trim())
  // A heading's line, and not one that starts with "#3409".
  const heads = (line: string) => /^#{1,6}\s/.test(line)
  const words: string[] = []
  let fenced = false
  for (const line of lines) {
    if (/^(```|~~~)/.test(line)) fenced = !fenced
    // A heading names what follows: the words under it are read first.
    if (fenced || wordless(line) || heads(line)) {
      if (words.length > 0) break
      continue
    }
    // A link reads as its words.
    words.push(line.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1"))
  }
  const said = words.join(" ").replace(/ {2,}/g, " ")
  return firstLine(said) ?? firstLine(lines.find(heads)) ?? ""
}

/** What the preview names beside "Show full context". */
export function holdsOf(about: string): string[] {
  const holds: string[] = []
  // A table's rule under its head: one line of bars, dashes and colons.
  if (/^[ \t]*\|?[ \t]*:?-{3,}:?[ \t]*\|[ \t:|-]*$/m.test(about))
    holds.push("Table")
  if (PICTURE.test(about)) holds.push("Picture")
  if (/^\s*(```|~~~)mermaid\b/m.test(about)) holds.push("Diagram")
  return holds
}

/** A Question's answers as the drawer lays them out: the one that says no
 * once, with Esc; the main one, the first that allows once, with ⏎; the
 * others that go once; and those the Harness keeps for next time, under
 * More. Keys 1–9 pick them in the Harness's order. */
export function answersOf(choices: Choice[]): {
  decline?: Choice
  main?: Choice
  others: Choice[]
  kept: Choice[]
} {
  const once = choices.filter((choice) => !choice.always)
  const main = once.find((choice) => choice.allows)
  const decline = once.find((choice) => !choice.allows)
  return {
    decline,
    main,
    others: once.filter((choice) => choice !== main && choice !== decline),
    kept: choices.filter((choice) => choice.always),
  }
}

/** An answered Question, as its line (#3439, Roma's A): what was asked,
 * quiet, over what the Person decided, the brightest thing in it; what
 * opens from it by a click. */
export type Answered = {
  /** How it ended, which its mark says. */
  kind:
    | "chose"
    | "own"
    | "allowed"
    | "declined"
    | "skipped"
    | "closed"
    | "moved"
    | "refused"
  /** What was asked, its first line without markdown's marks. */
  asked: string
  /** What the Person decided, in their words where they wrote them. */
  decided: string
  /** The choice taken's own line: "Servers are free up to 50". */
  sub?: string
  /** What opens: every choice, the one taken marked, and the Agent's. */
  choices?: { name: string; sub?: string; taken: boolean; pick?: boolean }[]
  /** A form's answers, by field, where it asked more than one thing. */
  values?: Said[]
  /** The one choice made, where it says what it looks like. */
  chosen?: OptionChoice
}

/** The App that asks to hand a Task to another Harness, "Move to Codex?",
 * as a move of the Task. */
const HANDOFF = "agents.switch"

export function answeredOf(question: QuestionBody): Answered {
  const { choices, form, state, answer, values } = question
  const asked = headline(question.title)
  if (state !== "answered")
    return { kind: "closed", asked, decided: "No longer asked" }
  // A move says how many of its Tasks the Person ticked (#2866): the
  // engine tells the Agent what moved, in its own message after it.
  if (question.moves_to !== undefined) {
    const field = tasksField(form)
    const ticked = field && values?.[field.id]
    const moved = Array.isArray(ticked) ? ticked.length : 0
    const of = rowsOf(field).length
    if (moved === 0) return { kind: "refused", asked, decided: "Refused" }
    return {
      kind: "moved",
      asked,
      decided: "Allowed",
      ...(of > 1 && { sub: `${moved} of ${of} Tasks` }),
    }
  }
  if (form) return formAnswered(question, form, asked)
  const chosen = choices.find((choice) => choice.id === answer)
  const offered = choices.map((choice) => ({
    name: plain(choice.name),
    taken: choice === chosen,
  }))
  // A hand-off to another Harness is a move of the Task.
  if (chosen && question.app === HANDOFF)
    return {
      kind: chosen.allows ? "moved" : "refused",
      asked,
      decided: chosen.allows ? "Allowed" : "Refused",
    }
  // What the Person wrote in place of a choice is theirs, in quotes.
  if (!chosen)
    return answer
      ? { kind: "own", asked, decided: `“${answer}”`, choices: offered }
      : { kind: "skipped", asked, decided: "Skipped", choices: offered }
  // An App's answers are its own words for what it asked.
  if (byApp(question))
    return {
      kind: chosen.allows ? "chose" : "declined",
      asked,
      decided: plain(chosen.name),
      choices: offered,
    }
  // Yes or no to one thing reads as what was allowed; a choice among more,
  // or how to carry out a plan, reads as the choice.
  const yesOrNo = choices.filter((c) => c.allows && !c.always).length <= 1
  if (!yesOrNo || question.plan !== undefined)
    return {
      kind: "chose",
      asked,
      decided: plain(chosen.name),
      choices: offered,
    }
  if (!chosen.allows)
    return {
      kind: "declined",
      asked: aboutWords(question),
      decided: "Declined",
    }
  return {
    kind: "allowed",
    asked: aboutWords(question),
    decided: chosen.always ? "Always allowed" : "Allowed",
  }
}

/** A form's answer: one question of choices says what was taken, with
 * every choice to open; one of the Person's own words says those; more
 * than one question says each answer. What was typed in a secret field
 * never shows. */
function formAnswered(
  question: QuestionBody,
  form: NonNullable<QuestionBody["form"]>,
  asked: string
): Answered {
  const { values } = question
  if (!values) return { kind: "skipped", asked, decided: "Skipped" }
  const filledIn = summary(form, values)
  if (filledIn.length === 0)
    return { kind: "skipped", asked, decided: "Nothing filled in" }
  const [only, ...more] = filledIn
  const field = form.find((one) => one.id === only.id)
  const input = field?.input
  if (more.length > 0 || field?.secret || !input) {
    const shown = filledIn.filter(
      (said) => form.find((one) => one.id === said.id)?.secret !== true
    )
    const said = shown
      .map((one) => one.value || (one.own && `“${one.own}”`))
      .filter(Boolean)
    return {
      kind: "chose",
      asked,
      decided: said.join(" · ") || "Answered",
      values: shown,
    }
  }
  if (input.kind !== "choice" && input.kind !== "choices")
    return { kind: "own", asked, decided: `“${only.value}”` }
  const taken = new Set([values[only.id]].flat().map(String))
  const pick =
    kept(question) && input.kind === "choice" ? input.default : undefined
  const choices = input.choices.map((choice) => ({
    name: choice.name,
    ...(choice.description && { sub: choice.description }),
    taken: taken.has(choice.value),
    ...(pick === choice.value && { pick: true }),
  }))
  if (!only.value)
    return { kind: "own", asked, decided: `“${only.own ?? ""}”`, choices }
  // Of several ticked, none is the one to show.
  const [one, ...rest] = [values[only.id]].flat()
  const chosen =
    rest.length === 0 ? input.choices.find((c) => c.value === one) : undefined
  return {
    kind: "chose",
    asked,
    decided: only.own ? `${only.value} · “${only.own}”` : only.value,
    ...(chosen?.description && { sub: chosen.description }),
    choices,
    ...(chosen?.preview && { chosen }),
  }
}

/** A key pressed in a Thread Pane while a Question waits, as far as it
 * matters to the Question. */
export type Press = {
  key: string
  /** Ctrl, ⌘, Alt or Shift is held. */
  mods: boolean
  /** An input method is composing text. */
  composing: boolean
  /** Something in the Pane acted on it already. */
  taken: boolean
  /** Where the focus is: the composer's text, another field, a control
   * (a button, a link, a choice), or none of these. */
  on: "composer" | "field" | "control" | "other"
  /** The composer held a message as the key went down: Enter sends it. */
  written: boolean
}

/**
 * The answer a key gives a Question that waits, if any: Esc says no, Enter
 * gives the main answer. A key something else in the Pane claims stays
 * its own: Esc a menu, the find bar or a dialog took; Enter a field or a
 * control takes, or the composer while a message is written in it. The
 * composer's text takes every Enter and Esc, but does nothing with Enter
 * when nothing is written, nor with Esc when no menu of its is open: its
 * Esc stops a turn only while no Question waits. An open menu keeps its
 * Esc from the Pane. A number in the empty composer goes to the Question
 * too, which takes only that of its own words: any other is written, and
 * marks its answer ({@link useMarked}, #5759).
 */
export function keyAnswer(
  press: Press
): "decline" | "main" | { number: string } | undefined {
  if (press.mods || press.composing) return undefined
  switch (press.key) {
    case "Escape":
      return press.taken && press.on !== "composer" ? undefined : "decline"
    case "Enter":
      if (press.on === "composer") return press.written ? undefined : "main"
      return press.taken || press.on !== "other" ? undefined : "main"
    default:
      return placeIn(press.key) >= 0 &&
        press.on === "composer" &&
        !press.written &&
        !press.taken
        ? { number: press.key }
        : undefined
  }
}

/** The choice key `key` picks, 1–9 in the Harness's order. */
export function choiceAt(choices: Choice[], key: string): Choice | undefined {
  return choices[placeIn(key)]
}

/** The key that picks `choice`, if one does: `choiceAt` the other way. */
export function numberOf(choices: Choice[], choice: Choice) {
  const at = choices.indexOf(choice) + 1
  return at >= 1 && at <= 9 ? String(at) : undefined
}

/** What such an answer says under the Question's title: the answer by its
 * name, the Person's own words, or that they skipped it, and in which
 * Task. */
export function beforeLine(decision: Decision): string {
  const { answer, words, task_title: task } = decision
  const told = firstLine(words)
  const said = [answer, told && `“${told}”`].filter(Boolean)
  const what = said.length > 0 ? said.join(", ") : "skipped"
  return `Answered before in ${task || "a Task"}: ${what}`
}

/** A page as its card names it: `owner/repo#12`, or the address whole
 * for one it does not read. */
export function pageName(page: string): string {
  const match =
    /^https?:\/\/[^/]+\/([^/]+\/[^/]+)\/(?:pull|issues)\/(\d+)/.exec(page)
  return match ? `${match[1]}#${match[2]}` : page
}
