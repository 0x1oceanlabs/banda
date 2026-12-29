/**
 * What the Question an Agent asks to move Tasks to another account says
 * (#2866; mock A of 2026-12-10): each account's line from `limits`, the
 * Tasks with their ticks, and the words of its answer.
 */
import type { Field } from "@banda/contract/agents"
import type { HarnessView, Limits } from "@banda/contract/harnesses"
import { arcClock as clock } from "../thread/arc-words"
import { outOf, usedOf } from "../thread/starts-on"
import { left } from "@banda/ui/lib/words"

/** One account as the Question shows it: its name, and its fullest
 * window's share spent and when it starts again, when read. */
export type AccountLine = {
  id: string
  name: string
  used?: number
  /** "Weekly 92% spent · starts again in 1d". */
  words?: string
  warns: boolean
}

/** A Task the Question asks to move: its ID, title and the account it is
 * on, as the form's row says them. */
export type MoveRow = { task: string; title: string; from: string }

/** The form's field of Tasks: its one field of choices. */
export function tasksField(form: Field[] | undefined): Field | undefined {
  return form?.find((one) => one.input.kind === "choices")
}

/** The rows of that field. */
export function rowsOf(field: Field | undefined): MoveRow[] {
  if (field?.input.kind !== "choices") return []
  return field.input.choices.map((choice) => ({
    task: choice.value,
    title: choice.name,
    // The engine names the account each Task is on in its row.
    from: choice.description ?? "",
  }))
}

/** Account `id`'s line, from what `limits` last read of it: its fullest
 * window, or when it is out, until when. */
export function accountLine(
  id: string,
  harnesses: readonly HarnessView[],
  limits: readonly Limits[],
  now: number,
  warn: number
): AccountLine {
  const read = limits.find(
    (one) => one.harness === id || one.also?.includes(id)
  )
  const name = harnesses.find((one) => one.id === id)?.name ?? read?.name ?? id
  const windows = read?.windows ?? []
  const fullest = windows.toSorted((a, b) => usedOf(b, now) - usedOf(a, now))[0]
  if (!fullest) return { id, name, warns: false }
  const used = Math.round(usedOf(fullest, now))
  const out = outOf(read, now)
  const again = out
    ? out.until === undefined
      ? " · out"
      : ` · out until ${clock(out.until, now)}`
    : fullest.resets_at === undefined
      ? ""
      : ` · starts again in ${left(fullest.resets_at, now)}`
  return {
    id,
    name,
    used,
    words: `${fullest.label} ${used}% spent${again}`,
    warns: used >= warn,
  }
}

/** The accounts the Question shows: those its Tasks are on, each once,
 * then the one they would move to. */
export function accountsOf(rows: readonly MoveRow[], to: string): string[] {
  const from = [...new Set(rows.map((row) => row.from))]
  return [...from.filter((id) => id !== to), to]
}

/** The words of its answer: "Move 2 Tasks to C2". */
export function moveWords(count: number, to: string): string {
  return `Move ${count} ${count === 1 ? "Task" : "Tasks"} to ${to}`
}
