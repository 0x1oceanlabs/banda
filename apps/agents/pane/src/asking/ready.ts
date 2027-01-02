/**
 * What of a Question the Banda menu answers there (ADR 0233, decision 3):
 * its ready answers, each whole, and the Person's own words where it takes
 * them. Pure, so plain tests cover it.
 */
import { PICTURE, unmarked } from "../entries/parts/messageText"
import { answersOf, holdsOf, pageName } from "./asking"
import { asked, asksOf, problem, takesDraft, type Values } from "./form"
import { Refused } from "@banda/contract"
import type { Field } from "@banda/contract/agents"
import type { QuestionBody } from "../thread/asks"
import { kept } from "../thread/kept"

/** What `agents.answer` takes of an answer. */
export type Reply = { choice: string; values?: Values }

export type ReadyAnswer = {
  id: string
  /** Its number on the Question's card, 1 to 9: one number is one answer in
   * both. */
  number?: number
  name: string
  /** Its own line, as its Agent wrote it. */
  about?: string
  /** The one its Agent would choose. */
  recommended?: true
  reply: Reply
}

export type Ready = {
  answers: readonly ReadyAnswer[]
  /** What it asks, which a form's field may say in place of its title. */
  title: string
  /** The page it decides, by its name: "owner/repo#12". */
  decides?: string
  /** What it is about, whole. */
  about?: string
  /** The answer `words` are; throws why, where they do not fit. */
  own?: (words: string) => Reply
}

/** The most of what a Question is about that is read here, in lines, and
 * the letters a line of the menu holds. */
const LINES = 4
const LINE = 90

/** A mark that starts what is no line of words: a heading, a table's row,
 * a fence, a rule, a formula, a tag, or code set in. */
const NO_WORDS =
  /^(?:#{1,6}\s| {0,3}(?:\||```|~~~|\$\$|<|[-=*_]{3,}\s*$)| {4}|\t)/
/** A picture, or words that lead elsewhere. */
const LEADS = /\[[^\]]*\]\([^)]*\)/
const LISTED = /^(?:([-*+])|(\d+[.)]))\s+/

/** An Agent's words where they are short and plain, whole and without
 * markdown's marks; none for any other, which are read in the Task. */
export function glanceOf(words: string): string | undefined {
  const lines = words.trim().split("\n")
  if (
    LEADS.test(words) ||
    holdsOf(words).length > 0 ||
    lines.some((line) => NO_WORDS.test(line))
  )
    return undefined
  // A paragraph is one run, whatever lines it was written in.
  const said: string[] = []
  let goesOn = false
  for (const line of lines) {
    const [listed = "", dot, number] = LISTED.exec(line.trim()) ?? []
    const text = unmarked(line.trim().slice(listed.length))
    const mark = dot ? "• " : number ? `${number} ` : ""
    if (text && goesOn && !mark) said.push(`${said.pop()} ${text}`)
    else if (text) said.push(mark + text)
    goesOn = text !== ""
  }
  const many = said.reduce((sum, one) => sum + Math.ceil(one.length / LINE), 0)
  return many <= LINES ? said.join("\n") : undefined
}

/** `words` of `question` as they read without markdown's marks. A permission's
 * stay as they came: its title may be the very command one says yes to, whose
 * own `*` and backticks are no marks. */
export const readsOf = (
  { form, app }: Pick<QuestionBody, "form" | "app">,
  words: string
) => (form || app ? unmarked(words).trim() : words)

const numberAt = (place: number) => (place < 9 ? place + 1 : undefined)

/** What `question` asks and is about, both whole; none where either is more
 * than words to read at a glance. */
function saidOf(question: QuestionBody, field: Field | undefined) {
  const asks = field && asksOf(question.title, field)
  const title = asks?.question ?? question.title
  const words = [
    ...(asks && !asks.question ? [!asks.said && asks.name, asks.help] : []),
    question.note,
    question.about,
  ]
  const about = glanceOf(words.filter(Boolean).join("\n\n"))
  if (about === undefined || PICTURE.test(title)) return undefined
  const { on } = question
  return {
    title: readsOf(question, title),
    ...(on && { decides: pageName(on) }),
    ...(about && { about }),
  }
}

/**
 * The ready answers of `question`; none once it ended, or where it takes more than a glance
 * and a pick, so it is answered in its Task: a plan, a Crew, a move, a
 * form of several fields, a choice with a look of its own, or one that is
 * about more than `glanceOf` reads: it is never cut. What its Harness
 * would keep for next time is there alone too.
 */
export function readyOf(question: QuestionBody): Ready | undefined {
  const { choices, form, plan, start, moves_to } = question
  if (question.state !== "open") return undefined
  if (plan !== undefined || start || moves_to !== undefined) return undefined
  const [field, ...more] = asked(form ?? [])
  const said = saidOf(question, field)
  if (!said) return undefined
  if (!form) {
    const once = choices.filter((choice) => !choice.always)
    // One that is allowed only for good offers here no "No" alone.
    const allows = (some: typeof choices) => some.some((one) => one.allows)
    if (once.length === 0 || (allows(choices) && !allows(once)))
      return undefined
    return {
      ...said,
      answers: once.map((choice) => ({
        id: choice.id,
        number: numberAt(choices.indexOf(choice)),
        name: readsOf(question, choice.name),
        reply: { choice: choice.id },
      })),
    }
  }
  const { main } = answersOf(choices)
  if (!main || !field || more.length > 0 || field.secret) return undefined
  const { input } = field
  if (
    input.kind !== "choice" ||
    input.choices.some(
      ({ preview, description = "" }) =>
        preview || glanceOf(description) === undefined
    )
  )
    return undefined
  const other = form.find(({ id }) => id === field.other)
  return {
    ...said,
    answers: input.choices.map(({ value, name, description }, at) => ({
      id: value,
      number: numberAt(at),
      name,
      ...(description && { about: glanceOf(description) }),
      ...(kept(question) &&
        input.default === value && { recommended: true as const }),
      reply: { choice: main.id, values: { [field.id]: value } },
    })),
    ...(other &&
      takesDraft(form, field) && {
        own: (words: string) => {
          const refused = problem(other, words)
          if (refused) throw new Refused({ code: "invalid", message: refused })
          return { choice: main.id, values: { [other.id]: words } }
        },
      }),
  }
}
