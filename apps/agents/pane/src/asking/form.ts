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

/** `draft` with `value` picked in `field`, as its number picks it: the one
 * of one choice, whose own words were another answer and go; of several it
 * is ticked, or no longer. */
export function pickIn(draft: Draft, field: Field, value: string): Draft {
  const { id, input, other } = field
  if (input.kind !== "choices")
    return {
      ...draft,
      [id]: value,
      ...(other !== undefined && { [other]: "" }),
    }
  const picks = Array.isArray(draft[id]) ? draft[id] : []
  return {
    ...draft,
    [id]: picks.includes(value)
      ? picks.filter((one) => one !== value)
      : [...picks, value],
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
 * as the card's title, where the form's own does not; its short name; and
 * a line of help. */
export type Asks = {
  question?: string
  name?: string
  /** The form's title says it already: the name is for a screen reader. */
  said?: boolean
  help?: string
}

/** What Claude Code's adapter says over several questions, and Codex's
 * over any. They say nothing the card's head does not, and by them it is
 * known where each puts its question. */
const CLAUDE_ASKS = "Please answer the following questions."
const CODEX_ASKS = "Codex needs your input to continue."

/** Whether a form's own title is no question, and its fields ask. */
export const saysNothing = (title: string) =>
  [CLAUDE_ASKS, CODEX_ASKS].includes(title.trim())

/** What `field` asks under the form's own `title`. Claude Code asks one
 * question in the form's title and several in each field's description,
 * under a short title, "Colour"; Codex asks in the field's title, the
 * short one after it. Any other form asks in its own title, and its
 * fields have names, "Email", and help, which may say what the title does
 * not; only Claude Code's one question of choices has a name, "Colour",
 * that says no more than "Which colour?". A checkbox says its own words. */
export function asksOf(title: string, field: Field): Asks {
  const own = field.title.trim()
  const words = field.description?.trim()
  if (field.input.kind === "toggle") return { name: own }
  // The engine names a field its Harness gave no title by its id.
  const name = field.title === field.id ? undefined : own || undefined
  if (title.trim() === CLAUDE_ASKS && words) return { question: words, name }
  if (saysNothing(title))
    return name ? { question: name, name: words } : { question: words || own }
  const said =
    field.id === "question_0" &&
    /[?？]/.test(title) &&
    !words &&
    (field.input.kind === "choice" || field.input.kind === "choices")
  return {
    name: own || undefined,
    ...(said && { said }),
    help: words || undefined,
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
