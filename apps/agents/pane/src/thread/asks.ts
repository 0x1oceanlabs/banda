/**
 * The Questions a Thread holds: who asks each, which wait for the Person
 * and in what order, and what a message says to the Agent's own (ADR
 * 0103, decision 28; ADR 0191). Pure, read from the Thread's state.
 */
import type { Body, Item } from "@banda/contract/agents"
import { kept } from "./kept"
import type { ThreadState } from "./state"

/** A Question the Agent asks, as the Thread shows it. */
export type QuestionBody = Extract<Body, { kind: "question" }>

/** An item that is a Question. */
export type Asked = Item & { body: QuestionBody }

/** Whether a sub-agent or a Crew's agent asks, not the Agent itself: the
 * Thread's Question all the same, about a call of its own (ADR 0103,
 * decision 28). */
export function byOther(question: Pick<QuestionBody, "sub" | "crew">): boolean {
  return question.sub !== undefined || question.crew !== undefined
}

/** The Question the Agent waits on, if any: the first of its own still
 * open, or else the first a sub-agent asks (ADR 0103, decision 28); one
 * Banda keeps past its turn waits beside those, after them (ADR 0191). */
export function asked(state: ThreadState): Asked | undefined {
  return openAsks(state)[0]
}

/** Every Question that waits for the Person, the one the Agent waits on
 * first, as {@link asked} says, and each kind in the order it came. */
export function openAsks(state: ThreadState): Asked[] {
  const rank = ({ body }: Asked) => (kept(body) ? 2 : byOther(body) ? 1 : 0)
  return state.items
    .filter(isOpenAsk)
    .sort((one, other) => rank(one) - rank(other))
}

/** Whether `item` is a Question that waits for the Person. */
export function isOpenAsk(item: Item): item is Asked {
  return item.body.kind === "question" && item.body.state === "open"
}

/** Whether an App asks, not a Harness: it acts on the answer itself, and
 * what it keeps of a no may hold for more than this Task. */
export function byApp(question: Pick<QuestionBody, "app">): boolean {
  return question.app !== undefined
}

/** Whether the Task's own Agent asks, by its Harness or by Banda's `ask`:
 * no sub-agent, and no App of its own words. */
export function byHarness(
  question: Pick<QuestionBody, "app" | "sub" | "crew">
): boolean {
  return !byOther(question) && (!byApp(question) || kept(question))
}

/** The answer a message says to the Question docked, when it says one, as
 * its engine decides too (`questions::says_no`): no, once, and only to the
 * Agent's own. A sub-agent's Question stays open
 * as the message goes to the Agent (ADR 0103, decision 28), and so does an
 * App's, whose no is the Person's to press. */
export function declined(
  state: ThreadState
): { item: string; choice: string } | undefined {
  const asking = asked(state)
  if (!asking || byOther(asking.body) || byApp(asking.body)) return undefined
  const choice = declineOnce(asking.body)
  return choice === undefined ? undefined : { item: asking.id, choice }
}

/** The answer that says no just this once, if the Question offers one. As
 * the engine does, it never picks one the Harness keeps for next time. */
export function declineOnce(question: QuestionBody): string | undefined {
  return question.choices.find((choice) => !choice.allows && !choice.always)?.id
}
