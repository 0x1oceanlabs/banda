/**
 * A Question of another machine's Project pointed at in a chat (#4091):
 * what a read of `agents.pointed` shows, and the answer the card sends
 * by the Window's `agents.answer`, which goes to that machine.
 *
 * Nothing tells this machine as that Question is answered there (#4096):
 * its card reads it again as it comes into sight, as the window comes to
 * the front, as it sends an answer, and every {@link AGAIN} while it
 * waits in sight. The asking engine judges an answer all the same: one to
 * a Question answered, closed or gone it refuses, in its own words, and
 * the card's next read draws it so.
 */
import { Lost, Refused, Unreachable, type JsonValue } from "@banda/contract"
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

/** The name of the Task that asks, with its machine where it is read
 * from another. */
export const taskOf = ({ title, machine }: Pointed) =>
  machine ? `${title} on ${machine}` : title

export function shownOf(reading: Reading): Shown {
  if (reading.state === "loading") return { kind: "none" }
  if (reading.state === "ready") {
    return { kind: "card", view: reading.view, task: taskOf(reading.view) }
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

/** What a card shows after a read that failed with `error`: one refused
 * says why; one that did not reach that machine (`Lost`, `Unreachable`)
 * keeps what the card showed, so the chat does not jump as a relay
 * blinks, and is out of reach where it showed nothing yet. A refusal sent
 * or not, as for a method that engine lacks, is no blink. */
export function readingAfter(last: Reading, error: unknown): Reading {
  if (error instanceof Refused)
    return { state: "refused", code: error.refusal.code }
  const blink = error instanceof Lost || error instanceof Unreachable
  return blink && last.state !== "loading"
    ? last
    : { state: "refused", code: "unreached" }
}

/** Whether it was read waiting for an answer. */
const waits = (reading: Reading) =>
  reading.state === "ready" && open(reading.view)

/** Whether its Question waits for an answer, as read. */
const open = (view: Pointed) =>
  view.question.body.kind === "question" && view.question.body.state === "open"

/** Whether a card reads again as it comes into sight or the window comes
 * to the front: one that waits, in sight; one that did not reach that
 * machine, which then waits for the next; never one answered, gone,
 * refused there, or of a machine from before. */
export function looks(reading: Reading, seen: boolean): boolean {
  if (reading.state === "refused") return reading.code === "unreached"
  return seen && waits(reading)
}

/** How often a card that waits in sight reads its Question again. */
export const AGAIN = 30_000

/** How old a read may be that a card coming into sight, or the window
 * coming to the front, does not read again. */
export const FRESH = 5_000

/** Whether a card reads again by the clock: read open, in sight in a
 * window in front, and no answer of its own on the way. Answered, gone,
 * out of reach or away, it does not spin. */
export function due(reading: Reading, seen: boolean, busy: boolean): boolean {
  return seen && !busy && waits(reading)
}

/** The clock of a card's reads: `read` every {@link AGAIN} while `due`;
 * it gives what stops it. */
export function rereads(read: () => void, due: boolean): () => void {
  if (!due) return () => {}
  const timer = setInterval(read, AGAIN)
  return () => clearInterval(timer)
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
  waiting && open(view)
