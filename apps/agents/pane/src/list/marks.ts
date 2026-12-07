/**
 * The turn a Person sees settled in a Thread. What a Thread means to its
 * Person, its mark and where it stands, is its engine's to say (ADR 0169):
 * `markSaid` in the kit's `status.ts` makes the mark of that word.
 */
import type { TurnId, TurnView } from "@banda/contract/agents"

/**
 * The turn a Person sees settled in a Thread they look at: its latest turn
 * that began, once that ended. As the engine has it, a turn that waits, or
 * that a Person took back, never began.
 */
export function settledTurn(turns: readonly TurnView[]): TurnId | undefined {
  const begun = turns.filter(
    (turn) => turn.state !== "queued" && turn.state !== "withdrawn"
  )
  const latest = begun.at(-1)
  return latest && latest.state !== "running" ? latest.id : undefined
}
