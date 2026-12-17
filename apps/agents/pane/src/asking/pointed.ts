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

/** What a read shows: nothing while it reads, so the chat does not jump;
 * the card; a quiet line where its Question is gone; or the line a window
 * from before draws, which names its Task and machine, where it is out of
 * reach or that machine answers no `pointed`, as one from before. */
export type Shown =
  | { kind: "none" }
  | { kind: "card"; view: Pointed; task: string }
  | { kind: "quiet"; why: string }
  | { kind: "line" }

export function shownOf(reading: Reading): Shown {
  if (reading.state === "loading") return { kind: "none" }
  if (reading.state === "ready") {
    const { title, machine } = reading.view
    const task = machine ? `${title} on ${machine}` : title
    return { kind: "card", view: reading.view, task }
  }
  // Gone, it says so; else, as refused to this Person or Project, it
  // still says where to answer.
  return reading.code === "not_found"
    ? { kind: "quiet", why: GONE }
    : { kind: "line" }
}

const GONE = "The Question pointed at here is gone."

/** What a chat says, for a refusal's `code`, of a Question pointed at
 * that is gone or out of reach; none for any other. */
export function quietOf(code: string): string | undefined {
  if (code === "not_found") return GONE
  if (code === "forbidden")
    return "The Question pointed at here is out of your reach."
  return undefined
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
  return { ...args, ...(values && { values: values as JsonValue }) }
}

/** Whether the card waits for its answer: answered here, the reads after
 * not all done, and read open still. */
export const answering = (waiting: boolean, view: Pointed) =>
  waiting &&
  view.question.body.kind === "question" &&
  view.question.body.state === "open"
