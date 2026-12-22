import type { Can } from "@banda/contract/agents"
import { atWork } from "./facts"
import type { ThreadState } from "./state"

/** A turn can finish while a sub-agent or a Crew is still at work. */
export function lanesAtWork(state: ThreadState): boolean {
  return (
    state.subagents.some(atWork) ||
    state.crews.some((crew) => crew.state === "working")
  )
}

/**
 * The engine sends a Person's actions in `thread.can` (ADR 0170).
 * Fork and rewind (ADR 0027) can change for every turn when work starts
 * or ends. The Pane derives those two after a fact and on Reopen.
 * Checkpoints compare the result with the engine's `rules::can`.
 * Keep each turn whose actions have stayed the same.
 */
export function withCan(state: ThreadState): ThreadState {
  const opening = state.turns.find((turn) => turn.state !== "withdrawn")
  const seen = new Set<string>()
  const works = state.turns.some((turn) => turn.state === "running")
  const anyWaits = state.turns.some((turn) => turn.state === "queued")
  // Fork and rewind wait for any sub-agent or Crew at work (ADR 0103).
  const lanes = lanesAtWork(state)
  const turns = state.turns.map((turn) => {
    const first = !seen.has(turn.message)
    if (turn.state !== "withdrawn") seen.add(turn.message)
    const waits = turn.state === "queued"
    const free = !works && !lanes && !waits && turn.state !== "withdrawn"
    // Its Agent goes back to nothing it does not remember (#4733), but to
    // before the Task's first message, where a session starts anew.
    const fork = free && !turn.forgotten
    const back = free && (!turn.forgotten || opening?.id === turn.id)
    // Whether a Person opened it, as the engine says (#2285); where an
    // engine from before says none, whether a Person wrote its message.
    const byPerson =
      turn.by_person ??
      state.items.find((item) => item.id === turn.message)?.author.kind ===
        "person"
    const rewind = back && !anyWaits && byPerson && first
    // An engine from before says no `now` and never says `can` again:
    // nothing of the queue is offered there, where it would go stale.
    const said = state.now === undefined ? NOTHING : turn.can
    const can: Can = { ...said, fork, rewind }
    const same = (Object.keys(can) as (keyof Can)[]).every(
      (key) => turn.can[key] === can[key]
    )
    return same ? turn : { ...turn, can }
  })
  return turns.every((turn, i) => turn === state.turns[i])
    ? state
    : { ...state, turns }
}

/** What a Person may do with a turn before its `can` is worked out. */
export const NOTHING: Can = {
  stop: false,
  retry: false,
  edit: false,
  withdraw: false,
  steer: false,
  fork: false,
  rewind: false,
}
