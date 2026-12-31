/**
 * What of a Question the Banda menu answers there (ADR 0233, decision 3):
 * its ready answers, each whole, and the Person's own words where it takes
 * them. Pure, so plain tests cover it.
 */
import { answersOf, plain } from "./asking"
import { asked, problem, takesDraft, type Values } from "./form"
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
  /** It says no. */
  declines?: true
  reply: Reply
}

export type Ready = {
  answers: readonly ReadyAnswer[]
  /** The answer `words` are, or why they do not fit. */
  own?: (words: string) => Reply | { refused: string }
}

/**
 * The ready answers of `question`; none where it takes more than a glance
 * and a pick, so it is answered in its Task: a plan, a Crew, a move, a
 * form of several fields, a choice with a look of its own. What its Harness
 * would keep for next time is there alone too.
 */
export function readyOf(question: QuestionBody): Ready | undefined {
  const { choices, form, plan, start, moves_to } = question
  if (plan !== undefined || start || moves_to !== undefined) return undefined
  if (!form)
    return {
      answers: choices
        .filter((choice) => !choice.always)
        .map(({ id, name, allows }) => ({
          id,
          name: plain(name),
          ...(!allows && { declines: true as const }),
          reply: { choice: id },
        })),
    }
  const { main } = answersOf(choices)
  const [field, ...more] = asked(form)
  if (!main || !field || more.length > 0 || field.secret) return undefined
  const { input } = field
  if (input.kind !== "choice" || input.choices.some(({ preview }) => preview))
    return undefined
  const other = form.find(({ id }) => id === field.other)
  return {
    answers: input.choices.map(({ value, name, description }) => ({
      id: value,
      name,
      ...(description && { about: description }),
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
