/**
 * What a Thread's turns say of themselves: which one a Person sees
 * settled, and whether one was refused. What a Thread means to its Person,
 * its mark and where it stands, is its engine's to say (ADR 0169):
 * `markSaid` in the kit's `status.ts` makes the mark of that word.
 */
import type { Failure, TurnId, TurnView } from "@banda/contract/agents"

/**
 * The turn a Person sees settled in a Thread they look at: its latest turn
 * that began, once that ended. As the engine has it, a turn that waits, or
 * that a Person took back, never began, and one stopped as it waited is the
 * latest only where none ran.
 */
export function settledTurn(turns: readonly TurnView[]): TurnId | undefined {
  const begun = turns.filter(
    (turn) => turn.state !== "queued" && turn.state !== "withdrawn"
  )
  const ran = begun.filter((turn) => turn.state !== "stopped" || turn.started)
  const latest = ran.at(-1) ?? begun.at(-1)
  return latest && latest.state !== "running" ? latest.id : undefined
}

/** Whether a turn failed as its Harness refused what was asked, such as a
 * command it does not run in a Task: that broke nothing (#4733). */
export function refusedAsAsked(failure: Failure | undefined): boolean {
  return failure?.class === "provider" && !!failure.refused
}
