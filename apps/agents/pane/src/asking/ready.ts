/**
 * What of a Question the Banda menu answers there (ADR 0233, decision 3):
 * its ready answers, each whole, and the Person's own words where it takes
 * them. Pure, so plain tests cover it.
 */
import { CODE, PICTURE } from "../entries/parts/messageText"
import { answersOf, holdsOf, pageName } from "./asking"
import { asked, asksOf, problem, takesDraft, type Values } from "./form"
import type { Field } from "@banda/contract/agents"
import type { QuestionBody } from "../thread/asks"
import { kept } from "../thread/kept"

/** What `agents.answer` takes of an answer. */
export type Reply = { choice: string; values?: Values }

export type ReadyAnswer = {
  id: string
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
  /** The answer `words` are, or why they do not fit. */
  own?: (words: string) => Reply | { refused: string }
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
const LEADS = /!?\[[^\]]*\]\([^)]*\)/
const LISTED = /^(?:([-*+])|(\d+[.)]))\s+/

/** Code as it is fenced, or words marked bold or slanted at both ends. */
const MARKED = new RegExp(
  `${CODE.source}|\\*\\*(?=\\S)([^*\\n]+?)(?<=\\S)\\*\\*|(?<![\\w*])\\*(?=\\S)([^*\\n]+?)(?<=\\S)\\*(?![\\w*])`,
  "g"
)

/** Words without markdown's marks, and nothing else of them lost: code
 * keeps every character, as one says yes to a command by it, and a mark
 * with no other end stays. */
export const bare = (words: string) =>
  words.replace(
    MARKED,
    (_, fence?: string, code?: string, bold?: string, slanted?: string) =>
      fence ? code!.trim() : (bold ?? slanted)!
  )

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
    const text = bare(line.trim().slice(listed.length))
    const mark = dot ? "• " : number ? `${number} ` : ""
    if (text && goesOn && !mark) said.push(`${said.pop()} ${text}`)
    else if (text) said.push(mark + text)
    goesOn = text !== ""
  }
  const many = said.reduce((sum, one) => sum + Math.ceil(one.length / LINE), 0)
  return many <= LINES ? said.join("\n") : undefined
}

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
    title: bare(title).trim(),
    ...(on && { decides: pageName(on) }),
    ...(about && { about }),
  }
}

/**
 * The ready answers of `question`; none where it takes more than a glance
 * and a pick, so it is answered in its Task: a plan, a Crew, a move, a
 * form of several fields, a choice with a look of its own, or one that is
 * about more than `glanceOf` reads: it is never cut. What its Harness
 * would keep for next time is there alone too.
 */
export function readyOf(question: QuestionBody): Ready | undefined {
  const { choices, form, plan, start, moves_to } = question
  if (plan !== undefined || start || moves_to !== undefined) return undefined
  const [field, ...more] = asked(form ?? [])
  const said = saidOf(question, field)
  if (!said) return undefined
  if (!form)
    return {
      ...said,
      answers: choices
        .filter((choice) => !choice.always)
        .map(({ id, name }) => ({
          id,
          name: bare(name),
          reply: { choice: id },
        })),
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
    answers: input.choices.map(({ value, name, description }) => ({
      id: value,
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
          return refused
            ? { refused }
            : { choice: main.id, values: { [other.id]: words } }
        },
      }),
  }
}
