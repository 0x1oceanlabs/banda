/**
 * A Person's answer to their Agent's Question as it goes out on the page
 * it decides (#3445, #4297), which the card shows before it goes: the
 * engine posts it (`posts.rs`), and this reads the same, held equal by
 * `post-answer.test.ts`, which reads the cases the engine's test writes in
 * `post-answer.cases.json`.
 */
import type { Participant, PersonId } from "@banda/contract"
import type { Field } from "@banda/contract/agents"
import type { Values } from "./form"

/** Where the words say they were given. */
export const ANSWERED_IN = "Answered in Banda."

/** The answer of `values` to such a Question's `form`, as it reads: the
 * answer chosen, the Person's own words, or both; none for neither. The
 * engine posts it so, the Agent's words as plain text (`posts.rs`). */
export function postAnswer(form: Field[], values: Values): string | undefined {
  const answer = form.find((field) => field.id === "answer")
  const value = text(values, "answer")
  const chosen =
    value === undefined
      ? undefined
      : answer?.input.kind === "choice"
        ? (answer.input.choices.find((choice) => choice.value === value)
            ?.name ?? value)
        : value
  const own = ownWords(values)
  if (chosen === undefined) return own
  return own === undefined ? ended(chosen) : `${ended(chosen)} ${own}`
}

/** `name`, ended as a sentence: its own mark where it has one. */
function ended(name: string): string {
  return /[.?!]$/.test(name) ? name : `${name}.`
}

/** The Person's own words in `values`, trimmed; none for none. */
export function ownWords(values: Values): string | undefined {
  return text(values, "answer_custom")
}

/** The text of field `id`, trimmed; none for none. */
function text(values: Values, id: string): string | undefined {
  const value = values[id]
  return typeof value === "string" && value.trim() !== ""
    ? value.trim()
    : undefined
}

/** A page as its card names it: `owner/repo#12`, or the address whole
 * for one it does not read. */
export function pageName(page: string): string {
  const match =
    /^https?:\/\/[^/]+\/([^/]+\/[^/]+)\/(?:pull|issues)\/(\d+)/.exec(page)
  return match ? `${match[1]}#${match[2]}` : page
}

/**
 * Whether `reader`, the Person who reads the Task, may post again an
 * answer `answeredBy` gave: only the one who answered may, as the engine
 * refuses the rest (`posts::again`, #4366). With no reader, from an
 * engine from before, it is offered, and the engine still decides.
 */
export function postsAgain(
  answeredBy: Participant | undefined,
  reader: PersonId | undefined
): boolean {
  if (reader === undefined) return true
  return answeredBy?.kind === "person" && answeredBy.id === reader
}
