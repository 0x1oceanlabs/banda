/** What every entry's view is given (ADR 0091, decision 2). */
import type {
  Body,
  Crew,
  Item,
  ListedThread,
  Subagent,
  TurnView,
} from "@banda/contract/agents"
import type { Known } from "@banda/ui/lib/prompt"
import type { ComponentType } from "react"
import type { RowSaid } from "../thread/subagents"
import type { Asker } from "./parts/Brief"

/** An entry whose body is of kind `K`. */
export type EntryOf<K extends Body["kind"]> = Item & {
  body: Extract<Body, { kind: K }>
}

/** The facts its Thread knows about an entry, as data: the view calls the
 * Thread's acts itself (`useThreadAround`). */
export type EntryFacts = {
  /** How its turn stands, if it has one. */
  turn?: TurnView["state"]
  /** It is a call that waits for its Person's answer. */
  asks: boolean
  /** How long it took, in ms, when it is a thought and that is known. */
  took?: number
  /** Whether the Agent is still writing it. */
  live: boolean
  /** It folds words the Person looks for, so it opens to show them. */
  found?: boolean
  /** The other Thread whose Agent wrote it, if one did. */
  writer?: ListedThread | "gone"
  /** A reply's turn, to fork at its end; null when it may not yet. */
  forks?: TurnView | null
  /** A Person's message's first turn, to edit it from; null when it may
   * not. */
  edits?: TurnView | null
  /** The sub-agent an anchor names, as its row shows it; none for any
   * other entry, or one the Thread no longer has. */
  subagentRow?: SubagentRow
  /** A Person's message's sub-agents by their labels, for the chips that
   * name them (ADR 0103, decision 25); none for one that names none. */
  about?: ReadonlyMap<string, Subagent>
  /** What a Person's message's words are chips of: the Harness's commands
   * and skills, and the Thread's sub-agents; none for any other entry. */
  known?: Known
  /** What was written to a sub-agent after its brief, where it was sent:
   * the label of the one it went to, if the Thread still has it. */
  to?: string
  /** The same in that sub-agent's own Pane: who wrote it, over its
   * bubble. */
  wrote?: Asker
  /** The Crew an anchor names, as its card shows it (ADR 0103, decision
   * 18); none for any other entry. */
  crew?: Crew
  /** The Task of this Project a message the Agent sent went to, or
   * `"gone"` (ADR 0166, decision 11); none for any other entry. */
  goesTo?: ListedThread | "gone"
  /** Who a Question asked for, as its card names them: "Claude" (#3439);
   * none for any other entry. */
  agent?: string
  /** The message a reply answers, or `"gone"` (#2742, row 68); none for
   * any other entry. */
  quotes?: Item | "gone"
  /** It is Banda's word that opened a turn no Person did (#5597); none
   * for any other entry. */
  came?: true
  /** An Arc's Person wrote it into a turn that has not come to it yet
   * (#5644); none for any other entry. */
  unread?: true
  /** Where in the log a pointer heard last that its Question, on another
   * machine, moved (#4096); none for any other entry. */
  moved?: number
}

/** A sub-agent where it started (ADR 0103, decision 15): the same object
 * until its row says something else, so only that row draws again. */
export type SubagentRow = {
  lane: Subagent
  /** What its row says, as its Thread words it. */
  said: RowSaid
  /** Who set it to work, as its brief says: its Harness, "Claude". */
  asker: string
}

export type EntryProps<K extends Body["kind"]> = EntryFacts & {
  item: EntryOf<K>
}

/** How one kind of entry is drawn. */
export type EntryView<K extends Body["kind"]> = ComponentType<EntryProps<K>>
