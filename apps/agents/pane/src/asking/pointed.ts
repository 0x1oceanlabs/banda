/**
 * A Question of another machine's Project pointed at in a chat (#4091):
 * what a read of `agents.pointed` shows, and the answer the card sends
 * by the Window's `agents.answer`, which goes to that machine.
 */
import type { JsonValue } from "@banda/contract"
import type { Pointed } from "@banda/contract/agents"
import type { Values } from "./form"

/** A read of `agents.pointed`, or why there is none. */
export type Reading =
  | { state: "loading" }
  | { state: "ready"; view: Pointed }
  | { state: "refused"; code: string }

/** What a read shows: the card, a quiet line, or the line a window from
 * before draws, as while it reads and where that machine answers no
 * `pointed`, as one from before. */
export type Shown =
  | { kind: "card"; view: Pointed; task: string }
  | { kind: "quiet"; why: string }
  | { kind: "line" }

export function shownOf(reading: Reading): Shown {
  if (reading.state === "loading") return { kind: "line" }
  if (reading.state === "ready") {
    const { title, machine } = reading.view
    const task = machine ? `${title} on ${machine}` : title
    return { kind: "card", view: reading.view, task }
  }
  if (reading.code === "not_found")
    return { kind: "quiet", why: "The Question pointed at here is gone." }
  if (reading.code === "forbidden")
    return {
      kind: "quiet",
      why: "The Question pointed at here is out of your reach.",
    }
  return { kind: "line" }
}

/** When it reads again after its Person answered, which tells this Pane
 * nothing: an answer refused, as to a Question answered elsewhere
 * already, draws it answered so, and one that went nowhere open again,
 * to answer again. Then as it is drawn again. */
export const AFTER_ANSWER = [1_500, 5_000]

/** The Window's `agents.answer` for the very Question `view` read, in
 * `asker`, its Project. */
export function answerOf(
  asker: string,
  view: Pointed,
  choice: string,
  values?: Values
): { [key: string]: JsonValue } {
  const args = { project: asker, item: view.question.id, choice }
  return values ? { ...args, values: values as JsonValue } : args
}

/** Whether the card waits for its answer: answered here, the reads after
 * not all done, and read open still. */
export const answering = (waiting: boolean, view: Pointed) =>
  waiting &&
  view.question.body.kind === "question" &&
  view.question.body.state === "open"
