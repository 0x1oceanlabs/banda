/**
 * A Question's form as a Person fills it in: what they have typed so far,
 * what of it the Harness gets, and how the answer reads afterwards.
 */
import type { Field, FieldValue } from "@banda/contract/agents"

/** Each field as typed: text and numbers as strings, a toggle, the picks.
 * An empty string is a field left alone, a toggle among them. */
export type Draft = Record<string, string | boolean | string[]>

/** Only a field for plain words takes a draft. A choice can name a
 * separate field for them. Do not write to credentials or typed inputs. */
export function takesDraft(form: Field[], field: Field | undefined): boolean {
  if (!field || field.secret) return false
  const to =
    field.other === undefined
      ? field
      : form.find(({ id }) => id === field.other)
  return !!to && !to.secret && to.input.kind === "text" && !to.input.format
}

/** Typing replaces the answer. A side chat appends to the latest draft,
 * even if the Person edited it while waiting. Own words replace a single
 * pick and accompany multiple picks. */
export function writeOwn(
  draft: Draft,
  field: Field,
  text: string,
  append = false
): Draft {
  const other = field.input.kind === "text" ? field.id : field.other
  if (other === undefined) return draft
  const before = draft[other]
  const words =
    append && typeof before === "string" && before ? before + " " + text : text
  return {
    ...draft,
    [other]: words,
    ...(field.input.kind === "choice" && words.trim() && { [field.id]: "" }),
  }
}

/** What the Person filled in, by field. */
export type Values = Record<string, FieldValue>

/** A fresh form: every field at the Harness's default. A toggle the
 * Person must answer starts off; any other without a default, untouched. */
export function draftOf(form: Field[]): Draft {
  return Object.fromEntries(
    form.map(({ id, required, input }) => {
      switch (input.kind) {
        case "text":
        case "choice":
          return [id, input.default ?? ""]
        case "number":
          return [id, input.default?.toString() ?? ""]
        case "choices":
          return [id, input.default]
        case "toggle":
          return [id, input.default ?? (required ? false : "")]
      }
    })
  )
}

/** The value a field gets from what was typed in it, or none when it was
 * left alone. Text of spaces only counts as left alone. */
function valueOf(
  { input }: Field,
  typed: Draft[string] | undefined
): FieldValue | undefined {
  if (typeof typed === "boolean") return typed
  if (Array.isArray(typed)) return typed.length > 0 ? typed : undefined
  if (typed === undefined || typed.trim() === "") return undefined
  if (input.kind === "number") return Number(typed.trim())
  if (input.kind === "text" && input.format === "date_time") {
    // The picker gives local time; the Harness gets it with its offset.
    const at = new Date(typed)
    return Number.isNaN(at.getTime()) ? typed : at.toISOString()
  }
  return typed
}

/** Why what was typed in a field does not fit it, as the Person reads it. */
export function problem(
  field: Field,
  typed: Draft[string] | undefined
): string | undefined {
  const value = valueOf(field, typed)
  if (value === undefined) return undefined
  const { input } = field
  switch (input.kind) {
    case "number": {
      const number = Number(value)
      if (!Number.isFinite(number)) return "Type a number."
      if (input.integer && !Number.isInteger(number))
        return "Type a whole number."
      if (input.minimum !== undefined && number < input.minimum)
        return `At least ${input.minimum}.`
      if (input.maximum !== undefined && number > input.maximum)
        return `At most ${input.maximum}.`
      return undefined
    }
    case "text":
      // Characters as the engine counts them, not UTF-16 halves.
      return outside(
        [...String(value)].length,
        input.shortest,
        input.longest,
        "character"
      )
    case "choices":
      return outside(
        Array.isArray(value) ? value.length : 0,
        input.fewest,
        input.most,
        "choice"
      )
    default:
      return undefined
  }
}

function outside(
  count: number,
  fewest: number | undefined,
  most: number | undefined,
  what: string
): string | undefined {
  const of = (n: number) => `${n} ${what}${n === 1 ? "" : "s"}`
  if (fewest !== undefined && count < fewest) return `At least ${of(fewest)}.`
  if (most !== undefined && count > most) return `At most ${of(most)}.`
  return undefined
}

/** What the Harness gets: the fields the Person filled, as their kinds. */
export function filled(form: Field[], draft: Draft): Values {
  const values: Values = {}
  for (const field of form) {
    const value = valueOf(field, draft[field.id])
    if (value === undefined) continue
    if (typeof value === "number" && !Number.isFinite(value)) continue
    values[field.id] = value
  }
  return values
}

/** The form's questions, one to a page: every field but those that
 * answer another in the Person's own words, which go with it. */
export function asked(form: Field[]): Field[] {
  const others = new Set(form.flatMap((field) => field.other ?? []))
  return form.filter((field) => !others.has(field.id))
}

/** What a form's field says, as its card draws it: the question it asks,
 * as the card's title; or its `name`, a quiet line under the form's; its
 * label where that is for a screen reader alone; and a line of help. */
export type Asks = {
  question?: string
  name?: string
  label?: string
  help?: string
}

/** A question mark that ends a sentence, and not one in an address. */
const isQuestion = (words: string) => /[?？](\s|$)/.test(words)

/** What Claude Code's adapter and Codex's say over questions that say it
 * all themselves: the card's head says already that they ask. */
const SAYS_NOTHING = [
  "Please answer the following questions.",
  "Codex needs your input to continue.",
]
const saysNothing = (title: string) => SAYS_NOTHING.includes(title.trim())

/** What `field` asks under the form's own `title`; `alone` where the form
 * has no other. Harnesses put it in three places: Claude Code asks one
 * question in the form's title and several in each field's description,
 * under a label, "Colour"; Codex asks in the field's title, its label
 * after it. A label is hidden only beside the question it is of: else, as
 * an App's "Email", it stays in sight. A checkbox says its own words. */
export function asksOf(title: string, field: Field, alone: boolean): Asks {
  if (field.input.kind === "toggle") return {}
  const choice = field.input.kind === "choice" || field.input.kind === "choices"
  // The engine names a field the Harness gave no title by its id: its
  // choices say what it is, a box to write in has no other name.
  const label = choice && field.title === field.id ? "" : field.title.trim()
  const words = field.description?.trim() ?? ""
  const help = words ? { help: words } : {}
  if (choice && isQuestion(words) && !isQuestion(label))
    return { question: words, ...(label && { label }) }
  if (alone && !saysNothing(title)) {
    if (!label) return help
    if (choice && !words && isQuestion(title)) return { label }
    return { name: label, ...help }
  }
  if (!label && words) return { question: words }
  return { question: label || field.title, ...help }
}

/** How the card of a form titled `title` asks `fields`: whether its title
 * is the question asked now, which the form draws, and whether its own
 * says more than that, as a quiet line over it. */
export function headOf(
  title: string,
  fields: Field[]
): { inForm: boolean; says: boolean } {
  const alone = fields.length === 1
  const asks = fields.map((field) => asksOf(title, field, alone).question)
  const own = title.trim()
  return {
    inForm: fields.length > 1 || asks[0] !== undefined,
    says: !saysNothing(own) && !asks.includes(own),
  }
}

/** Whether field `field` is answered: filled, or its own words are. */
export function answered(field: Field, values: Values): boolean {
  return (
    field.id in values || (field.other !== undefined && field.other in values)
  )
}

/** Whether the form can go: every field it needs is answered, and every
 * field filled takes what was typed in it. */
export function ready(form: Field[], draft: Draft): boolean {
  const values = filled(form, draft)
  return form.every(
    (field) =>
      (!field.required || answered(field, values)) &&
      problem(field, draft[field.id]) === undefined
  )
}

/** One answer as a Person reads it: the field's title, what was chosen,
 * and what they said in their own words. */
export type Said = { id: string; title: string; value: string; own?: string }

/** The answer as a Person reads it: each answered field, by its title;
 * the words that answer a field go with it. */
export function summary(form: Field[], values: Values): Said[] {
  return asked(form).flatMap(({ id, title, input, other }) => {
    const words = other === undefined ? undefined : values[other]
    const own = typeof words === "string" ? words : undefined
    const value = values[id]
    if (value === undefined)
      return own === undefined ? [] : [{ id, title, value: "", own }]
    const name = (v: string) =>
      input.kind === "choice" || input.kind === "choices"
        ? (input.choices.find((c) => c.value === v)?.name ?? v)
        : v
    const read =
      typeof value === "boolean"
        ? value
          ? "Yes"
          : "No"
        : Array.isArray(value)
          ? value.map(name).join(", ")
          : name(String(value))
    return [{ id, title, value: read, ...(own !== undefined && { own }) }]
  })
}
