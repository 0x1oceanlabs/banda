/**
 * The words a Person's answer to their Agent's Question goes out in on
 * the page it decides (#3445, #4297), as the card shows them before it
 * goes: the engine makes them (`posts.rs`), and these are the same, held
 * equal by `posting.test.ts`, which reads the cases the engine's test
 * writes in `posting.cases.json`.
 */
import type { Field } from "@banda/contract/agents"
import type { Values } from "./form"

/** Where the words say they were given. */
export const ANSWERED_IN = "Answered in Banda."

/** The words that go, as GitHub is given them: the question in bold,
 * the answer as given, and where it was given; none for no answer. The
 * title and the choice's name are the Agent's, and go as `plain`. */
export function postWords(
  title: string,
  form: Field[],
  values: Values
): string | undefined {
  const answer = answered(form, values, plain)
  return answer === undefined
    ? undefined
    : `**${plain(title)}**\n${answer}\n\n<sub>${ANSWERED_IN}</sub>`
}

/** The answer of `values` to such a Question's `form`, as it reads: the
 * answer chosen, the Person's own words, or both; none for neither. */
export function postAnswer(form: Field[], values: Values): string | undefined {
  return answered(form, values, (name) => name)
}

/** The Agent's `text` as it reads, with nothing in it that acts in the
 * Person's name (#4355): each ASCII mark is escaped, and an empty comment
 * follows each `@` and `#`, which GitHub would still take for a mention
 * or a reference. */
function plain(text: string): string {
  return text.replace(/[!-/:-@[-`{-~]/g, (mark) =>
    mark === "@" || mark === "#" ? `\\${mark}<!-- -->` : `\\${mark}`
  )
}

/** The answer, the chosen name as `named` writes it. */
function answered(
  form: Field[],
  values: Values,
  named: (name: string) => string
): string | undefined {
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
  const name = named(ended(chosen))
  return own === undefined ? name : `${name} ${own}`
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

/** Its number, `#12`, as the line after names it. */
export function pageNumber(page: string): string {
  const match = /\/(?:pull|issues)\/(\d+)/.exec(page)
  return match ? `#${match[1]}` : pageName(page)
}
