import type { Body, Field, OptionChoice } from "@banda/contract/agents"
import type { QuestionBody } from "../thread/asks"

/** A Question draws each of these as separate Markdown, each with a
 * first table. Name a part by its place in the saved Question, never by
 * what's expanded, selected or visible at the time (#4915). */
export type Part = "plan" | "title" | "about" | "description" | "preview"
export type Owner = Field | OptionChoice

export function* partsOf(question: QuestionBody) {
  for (const part of ["plan", "title", "about"] as const)
    yield { key: part, part, owner: undefined, text: question[part] }
  for (const [at, field] of (question.form ?? []).entries()) {
    const key = `field.${at}`
    yield { key, part: "description", owner: field, text: field.description }
    const { input } = field
    if (input.kind !== "choice" && input.kind !== "choices") continue
    for (const [i, choice] of input.choices.entries())
      for (const part of ["description", "preview"] as const)
        yield {
          key: `${key}.${i}.${part}`,
          part,
          owner: choice,
          text: choice[part],
        }
  }
}

/** A message, including a proposed plan, has just one body. */
export function textOf(body: Body, part?: string): string | undefined {
  if (body.kind === "message" && part === undefined) return body.text
  if (body.kind === "question")
    for (const piece of partsOf(body)) if (piece.key === part) return piece.text
}
