/**
 * A Question as the Person reads it (ADR 0058, decision 6): what it asks
 * in words with the command it is about apart, its answers and their keys,
 * and the one line it folds to once answered. Pure, so plain tests cover
 * it.
 */
import type {
  Choice,
  Decision,
  Item,
  OptionChoice,
  ToolKind,
} from "@banda/contract/agents"
import { CODE, firstLine, PICTURE } from "../entries/parts/messageText"
import { type Said, summary } from "./form"
import { rowsOf, tasksField } from "./switch-ask"
import { type Asked, byApp, byOther, type QuestionBody } from "../thread/state"

/** A title without markdown's code marks: a Harness writes a command as
 * `` `pnpm test` ``. */
export function plain(title: string): string {
  return title.replace(/`+/g, "").trim()
}

/** Every picture in an Agent's words. */
const PICTURES = new RegExp(PICTURE, "g")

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
  const does = about && ALLOWS[about]
  if (!does) return { words: title }
  return { words: `Allow ${name} to ${does}?`, detail: named(question.title) }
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
 * when it says no more. What it holds besides is behind "Show all". */
export function leadOf(about: string): string {
  // A picture is behind "Show all", among words too.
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

/** What it holds that is more than words, as "Show all" names it: "a
 * table", "a picture", "a diagram". */
export function holdsOf(about: string): string[] {
  const holds: string[] = []
  // A table's rule under its head: one line of bars, dashes and colons.
  if (/^[ \t]*\|?[ \t]*:?-{3,}:?[ \t]*\|[ \t:|-]*$/m.test(about))
    holds.push("a table")
  if (PICTURE.test(about)) holds.push("a picture")
  if (/^\s*(```|~~~)mermaid\b/m.test(about)) holds.push("a diagram")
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

/** The one line an answered Question folds to, as an answered Issue does:
 * "Allowed: pnpm test", "Declined: …", "You chose: …"; a form's answers
 * open from it. */
export type Folded = {
  kind: "allowed" | "declined" | "chose" | "answered" | "skipped" | "closed"
  text: string
  /** A form's answers, by field. */
  values?: Said[]
  /** The one choice made, where it says what it looks like. */
  chosen?: OptionChoice
}

export function foldedOf(question: QuestionBody): Folded {
  const { choices, form, state, answer, values } = question
  const title = headline(question.title)
  if (state !== "answered")
    return { kind: "closed", text: `No longer asked: ${title}` }
  // A move says how many of its Tasks the Person ticked (#2866): the
  // engine tells the Agent what moved.
  if (question.moves_to !== undefined) {
    const field = tasksField(form)
    const ticked = field && values?.[field.id]
    const moved = Array.isArray(ticked) ? ticked.length : 0
    const of = rowsOf(field).length
    return moved === 0
      ? { kind: "declined", text: `No: ${title}` }
      : { kind: "chose", text: `Yes, ${moved} of ${of} · ${title}` }
  }
  if (form) {
    if (!values) return { kind: "skipped", text: `Skipped: ${title}` }
    const filledIn = summary(form, values)
    if (filledIn.length === 0)
      return {
        kind: "answered",
        text: `Answered: ${title} · nothing filled in`,
      }
    // One question of choices says what was chosen at once: "Chose A ·
    // Which picker?". What was typed stays behind the line: it may be
    // long, or a secret.
    const [only, ...more] = filledIn
    const input = form.find((field) => field.id === only.id)?.input
    if (
      more.length === 0 &&
      (input?.kind === "choice" || input?.kind === "choices") &&
      only.value
    ) {
      // Of several ticked, none is the one to show.
      const [value, ...rest] = [values[only.id]].flat()
      const chosen =
        rest.length === 0
          ? input.choices.find(
              (choice) => choice.value === value && choice.preview
            )
          : undefined
      return {
        kind: "chose",
        text: `Chose ${only.value} · ${title}`,
        values: filledIn,
        chosen,
      }
    }
    return { kind: "answered", text: `Answered: ${title}`, values: filledIn }
  }
  const chosen = choices.find((choice) => choice.id === answer)
  // An App's answers are its own words for what it asked: both are said.
  if (chosen && byApp(question))
    return {
      kind: chosen.allows ? "chose" : "declined",
      text: `${plain(chosen.name)}: ${title}`,
    }
  // Yes or no to one thing reads as what was allowed; a choice among more,
  // or how to carry out a plan, reads as the choice.
  const yesOrNo = choices.filter((c) => c.allows && !c.always).length <= 1
  if (!chosen || !yesOrNo || question.plan !== undefined)
    return {
      kind: "chose",
      text: `You chose: ${chosen ? plain(chosen.name) : answer}`,
    }
  const what = aboutWords(question)
  if (!chosen.allows) return { kind: "declined", text: `Declined: ${what}` }
  return {
    kind: "allowed",
    text: `${chosen.always ? "Always allowed" : "Allowed"}: ${what}`,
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
 * Esc from the Pane.
 */
export function keyAnswer(press: Press): "decline" | "main" | undefined {
  if (press.mods || press.composing) return undefined
  switch (press.key) {
    case "Escape":
      return press.taken && press.on !== "composer" ? undefined : "decline"
    case "Enter":
      if (press.on === "composer") return press.written ? undefined : "main"
      return press.taken || press.on !== "other" ? undefined : "main"
    default:
      return undefined
  }
}

/** The choice key `key` picks, 1–9 in the Harness's order. */
export function choiceAt(choices: Choice[], key: string): Choice | undefined {
  return /^[1-9]$/.test(key) ? choices[Number(key) - 1] : undefined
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
