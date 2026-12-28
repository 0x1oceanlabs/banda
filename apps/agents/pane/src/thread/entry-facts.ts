/** What a Thread knows of each of its entries, as data (ADR 0091,
 * decision 2). An entry is memoised on these, so a fact that changes
 * nothing of an entry hands it the same values and it is not drawn again
 * (ADR 0088, decision 9); `entry-facts.test.ts` holds that. Each fact goes only
 * to the entries that show it: one that went to all would draw them all
 * again each time it changed. */
import type {
  Crew,
  CrewId,
  Item,
  SubagentId,
  TurnView,
} from "@banda/contract/agents"
import type { EntryFacts, SubagentRow } from "../entries/types"
import { unreadOf } from "./arc-chat"
import {
  isReply,
  type Listing,
  running,
  threadOf,
  type ThreadState,
  writerOf,
  writing,
} from "./state"
import { awaiting, thoughtTimes } from "./timeline"

/** What the facts are read from: worked out once for each state, not
 * again when only the list of Threads changes. */
export type Known = ReturnType<typeof knownOf>

/** Whether the notice `item` opened a turn no Person did: an Arc came by
 * itself for it. */
export const cameOf = ({ firsts }: Pick<Known, "firsts">, item: Item) =>
  item.body.kind === "notice" && firsts.get(item.id)?.by_person === false

/** `arc` as the Thread is an Arc's, whose Agent is `self`. */
export function knownOf(state: ThreadState, arc?: boolean, self?: string) {
  const turns = new Map(state.turns.map((one) => [one.id, one]))
  // The first turn of each message that opened one.
  const firsts = new Map<string, TurnView>()
  for (const turn of state.turns) {
    if (turn.state !== "withdrawn" && !firsts.has(turn.message)) {
      firsts.set(turn.message, turn)
    }
  }
  // The Thread's entries by their IDs, made once a reply asks. One not
  // there is gone once the Thread is read from its start, and else may be
  // on a page not yet read.
  let byId: Map<string, Item> | undefined
  const quoted = (id: string) =>
    (byId ??= new Map(state.items.map((one) => [one.id, one]))).get(id) ??
    (state.earlier === undefined ? ("gone" as const) : undefined)
  return {
    quoted,
    asks: awaiting(state),
    thoughts: thoughtTimes(state),
    live: running(state) !== undefined ? writing(state) : undefined,
    turns,
    firsts,
    moved: state.moved,
    unread: arc ? unreadOf(state, self) : undefined,
    turnState: (id: string | undefined) =>
      id === undefined ? undefined : turns.get(id)?.state,
  }
}

/** The facts of one entry; `rows` the sub-agents' rows the Thread shows,
 * `about` what its messages say of sub-agents (ADR 0103, decision 25);
 * `crews` its Crews. */
export function factsOf(
  known: Known,
  writers: Listing,
  rows: Map<SubagentId, SubagentRow> = new Map(),
  about: (item: Item) => Partial<EntryFacts> = () => ({}),
  crews: ReadonlyMap<CrewId, Crew> = new Map()
): (item: Item) => EntryFacts {
  const { quoted, asks, thoughts, live, turns, firsts, moved, turnState } =
    known
  return (item) => ({
    // Only a call shows how its turn stands.
    turn: item.body.kind === "tool" ? turnState(item.turn) : undefined,
    asks: asks.has(item.id),
    took: thoughts.get(item.id),
    live: item === live,
    writer: writerOf(writers, item),
    forks: forkAt(turns, item),
    // A closed Task has no composer to take a message after a rewind.
    edits: writers.closed ? undefined : editAt(firsts, item),
    quotes:
      item.body.kind === "message" && item.body.replies
        ? quoted(item.body.replies)
        : undefined,
    subagentRow:
      item.body.kind === "subagent" ? rows.get(item.body.subagent) : undefined,
    ...about(item),
    crew: item.body.kind === "crew" ? crews.get(item.body.crew) : undefined,
    goesTo:
      item.body.kind === "sent" && item.body.to.project === undefined
        ? threadOf(writers, item.body.to.thread)
        : undefined,
    came: cameOf(known, item) || undefined,
    moved: moved?.[item.id],
    unread: known.unread?.has(item.id) || undefined,
  })
}

/** A reply's turn, to fork the Thread at its end; null while it may not. */
export function forkAt(turns: Map<string, TurnView>, item: Item) {
  if (!isReply(item)) return undefined
  const its = item.turn === undefined ? undefined : turns.get(item.turn)
  return its && (its.can.fork ? its : null)
}

/** The turn that ran a Person's message first, to edit it from; null while
 * it may not. */
function editAt(firsts: Map<string, TurnView>, item: Item) {
  if (item.author.kind !== "person") return undefined
  const its = firsts.get(item.id)
  return its && (its.can.rewind ? its : null)
}
