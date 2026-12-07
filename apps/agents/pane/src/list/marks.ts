/**
 * What each Thread means to its Person, as Banda's mark shows it (ADR 0005,
 * decision 8): it asks them, it failed, it finished while they were away,
 * it works, or it rests. The engine says only what happened; these rules
 * say what that means here. Pure, so plain tests cover them.
 */
import type { ListedThread, TurnId, TurnView } from "@banda/contract/agents"
import type { MarkState } from "@banda/ui/components/banda-mark"
import { waiting } from "../thread/plan"

/**
 * A Thread's mark: the loudest thing about it the Person has not seen. A
 * turn that finished or failed settles once its host keeps it seen, the
 * latest that ended the Person saw (ADR 0096); a Question asks until it
 * is answered, seen or not.
 */
export function markOf(thread: ListedThread): MarkState {
  if (thread.asking.length > 0) return "asking"
  if (worksNow(thread)) return "working"
  const { latest } = thread
  if (!latest) return "rest"
  if (thread.seen === latest.turn) return "rest"
  switch (latest.state) {
    // A turn that went into a wait calls no one (ADR 0168, decision 1),
    // unless a step of its Plan waits for the Person.
    case "done":
      return latest.into_wait && !waiting(thread.plan) ? "rest" : "done"
    // The engine stopped while it ran: the turn did not finish either.
    case "failed":
    case "interrupted":
      return "failed"
    // The Person stopped it, so there is nothing to tell them.
    default:
      return "rest"
  }
}

/**
 * What a Thread waits on, when it may stand Waits on (ADR 0168, decision
 * 1): it waits on a fact, no step of its Plan waits for its Person, and
 * its latest turn did not fail. What asks, works or calls comes first, as
 * `standOf` has it. `waits_on` in the engine's standing.rs says the same.
 */
export function waitsOn({
  waits,
  plan,
  latest,
}: ListedThread): ListedThread["waits"] {
  if (!waits?.length || waiting(plan)) return undefined
  const failed = latest?.state === "failed" || latest?.state === "interrupted"
  return failed ? undefined : waits
}

/**
 * Whether a Thread works: its latest turn runs, or a sub-agent or a Crew
 * of it works on after that turn ended, so it is not Done until they end
 * (ADR 0103, decision 19). `ListedThread::works` in the engine says the
 * same.
 */
export function worksNow({ latest, subagents, crew }: ListedThread): boolean {
  return (
    latest?.state === "running" ||
    (subagents?.working ?? 0) > 0 ||
    crew !== undefined
  )
}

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
