/**
 * The Question an Agent asked with Banda's `ask` (ADR 0191): Banda keeps
 * it past its turn, so it holds none, and waits beside the turns that
 * come after.
 */
import type { QuestionBody } from "./state"

/** Who asks one: the engine's `own_asks::APP`. */
const OWN_ASK = "agents.asks"

/** Whether the Agent asked it with Banda's `ask`. */
export function kept(question: Pick<QuestionBody, "app">): boolean {
  return question.app === OWN_ASK
}
