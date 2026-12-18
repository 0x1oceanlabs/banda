/**
 * The words a Person's answer to their Agent's Question goes out in on
 * the page it decides (#3445, #4297), as the card shows them before it
 * goes: the engine makes them (`posts.rs`), and these are the same, held
 * equal by `posting.test.ts`, which reads the cases the engine's test
 * writes in `posting.cases.json`.
 */
import type { Field } from "@banda/contract/agents"
import type { Values } from "./form"

/** The App of a Question an Agent asked with Banda's `ask`. */
export const ASKS = "agents.asks"

/** The words that go: the question in bold, the answer as given, and
 * where it was given. A title's stars are written as stars. */
export function postWords(title: string, answer: string): string {
  const bold = title.replaceAll("*", "\\*")
  return `**${bold}**\n${answer}\n\n<sub>Answered in Banda.</sub>`
}

/** The answer of `values` to such a Question's `form`, as it goes: the
 * answer chosen, the Person's own words, or both; none for neither. */
export function postAnswer(form: Field[], values: Values): string | undefined {
  const text = (id: string) => {
    const value = values[id]
    return typeof value === "string" && value.trim() !== ""
      ? value.trim()
      : undefined
  }
  const answer = form.find((field) => field.id === "answer")
  const value = text("answer")
  const chosen =
    value === undefined
      ? undefined
      : answer?.input.kind === "choice"
        ? (answer.input.choices.find((choice) => choice.value === value)
            ?.name ?? value)
        : value
  const own = text("answer_custom")
  if (chosen !== undefined && own !== undefined)
    return `${ended(chosen)} ${own}`
  if (chosen !== undefined) return ended(chosen)
  return own
}

/** `name`, ended as a sentence: its own mark where it has one. */
function ended(name: string): string {
  return /[.?!]$/.test(name) ? name : `${name}.`
}

/** Whether the Person's own words are in `values`. */
export function ownWords(values: Values): boolean {
  const own = values.answer_custom
  return typeof own === "string" && own.trim() !== ""
}

/** A page as its card names it: `owner/repo#12`, or the address whole
 * for one it does not read. */
export function pageName(page: string): string {
  const match = /^https?:\/\/[^/]+\/([^/]+\/[^/]+)\/(?:pull|issues)\/(\d+)/.exec(
    page
  )
  return match ? `${match[1]}#${match[2]}` : page
}

/** Its number, `#12`, as the line after names it. */
export function pageNumber(page: string): string {
  const match = /\/(?:pull|issues)\/(\d+)/.exec(page)
  return match ? `#${match[1]}` : pageName(page)
}
