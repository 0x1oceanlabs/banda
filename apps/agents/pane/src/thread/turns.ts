import { type Engine, newId, PING, type ProjectId } from "@banda/contract"
import type { Can, TurnId, TurnView } from "@banda/contract/agents"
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

/** The first turn of the first message `state` holds: a Thread read in pages
 * holds every turn since (#5307). */
export function firstHeld({
  turns,
  items,
}: Pick<ThreadState, "turns" | "items">): TurnView | undefined {
  const asked = new Set(turns.map((turn) => turn.message))
  const first = items.find((item) => asked.has(item.id))
  return first && turns.find((turn) => turn.message === first.id)
}

/** Whether `state`, read in pages, lacks one of `turns`. */
export function missed(state: ThreadState, turns: readonly TurnId[]): boolean {
  if (state.earlier === undefined) return false
  const held = new Set(state.turns.map((turn) => turn.id))
  return turns.some((id) => !held.has(id))
}

/** `held` with the turns `told`, a page's, has that it lacks (`TaskAsk`'s
 * `joins_turns`), each before the first that stands after it; the same list
 * when none. Those held keep their order: a Task that came from another
 * machine has IDs of its clock. */
export function withTurns(
  held: TurnView[],
  told: readonly TurnView[]
): TurnView[] {
  const has = new Set(held.map((turn) => turn.id))
  const more = told.filter((turn) => !has.has(turn.id))
  if (more.length === 0) return held
  const all = [...held]
  for (const turn of more) {
    const next = all.findIndex((one) => standsAfter(one, turn))
    all.splice(next < 0 ? all.length : next, 0, turn)
  }
  return all
}

/** Whether `one` stands after `turn` in their Task: by `TurnView.place`, or
 * by when they were made, as their IDs say, where either has none, as one
 * that came by its event. */
const standsAfter = (one: TurnView, turn: TurnView): boolean =>
  one.place === undefined || turn.place === undefined
    ? one.id > turn.id
    : one.place > turn.place

/** `turns` with those that wait behind `begun`, in their order, if one
 * stands before it, as the engine puts them where a turn tried again
 * begins (`store::waiting_behind`). */
export function waitingBehind(turns: TurnView[], begun: string): TurnView[] {
  const waits = (turn: TurnView) => turn.state === "queued"
  const at = turns.findIndex((turn) => turn.id === begun)
  if (!turns.some((turn, i) => i < at && waits(turn))) return turns
  return [...turns.filter((turn) => !waits(turn)), ...turns.filter(waits)]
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

/** How long a Stop may take to its machine, in ms, 45 s: as long as the
 * window may take to call a silent machine away, two pings unanswered, and
 * longer than another command there may hold it up, 30 s. */
const STOP_WITHIN = 3 * PING.every

/** The turn Stop stops: the one that runs, else the last that waits. */
export const toStop = (turns: readonly TurnView[]): TurnView | undefined =>
  turns.findLast((turn) => turn.can.stop && turn.state === "running") ??
  turns.findLast((turn) => turn.can.stop)

/**
 * Stops a turn on its machine. One held on a road gone silent does nothing
 * there once its time is past (#4764): by then the Person may have heard
 * that it may not have gone, and want the turn to go on.
 */
export const stopTurn = (engine: Engine, turn: TurnId, project?: ProjectId) =>
  engine.commandAt("agents.stop", { turn }, project, newId(), {
    within: STOP_WITHIN,
  })
