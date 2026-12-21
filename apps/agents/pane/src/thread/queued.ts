/**
 * A Thread's queue as its Pane has it (ADR 0170, decision 5): the
 * messages that wait, whether one sent now reaches the Agent, and what a
 * Person does with one that waits. The engine decides each, by what it
 * says (`can`, `now`); this module reads that and sends its commands, and
 * the composer and the Queue ask it.
 */
import { useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type {
  Item,
  ItemId,
  Now,
  ThreadId,
  TurnView,
} from "@banda/contract/agents"
import type { ThreadState } from "./state"

/** A message that waits for its turn: shown after the Thread, where a
 * Person can change it, take it back or send it now. */
export type Waiting = { item: Item; turn: TurnView }

/** The messages that wait, in the order they will go: those a Person can
 * still change (`Can.edit`). A message tried again stays where it was,
 * since an earlier turn ran it. */
export function waiting(state: ThreadState): Waiting[] {
  const items = new Map(state.items.map((item) => [item.id, item]))
  return state.turns.flatMap((turn): Waiting[] => {
    const item = items.get(turn.message)
    // What Banda told the Agent waits as its line in the Task, not as
    // a message to edit (ADR 0159).
    const message = item?.body.kind === "message"
    return turn.can.edit && item && message ? [{ item, turn }] : []
  })
}

/** Whether a message sent now reaches the Agent as it works, as the
 * engine's `now` says: the window keeps no rule of it (ADR 0170,
 * decision 3). */
export function steerable(state: ThreadState): boolean {
  return state.now === "joins" || state.now === "takes_over"
}

/** Why a message that waits cannot go now, when more than its place in
 * the queue keeps it (ADR 0170, decision 1): the Agent asks something
 * first, its turn takes no more, as it is stopping or `/clear` waits for
 * its end (#4733), or Banda restarts first (ADR 0086,
 * decision 6). A held queue says its own, with Continue; with none of
 * these, or a `now` this window does not know, it is only Queued. */
export function whyWaits(
  now: Now | undefined,
  held: boolean,
  name: string
): { word: string; title: string } | undefined {
  // The engine says a held queue as `stopping` too: Continue says it.
  if (held) return undefined
  if (now === "asks")
    return {
      word: "Waits for your answer",
      title: `${name} asks you something first: it goes once you answer.`,
    }
  if (now === "stopping")
    return {
      word: "Waits for this turn",
      title: "It goes once the turn that runs has ended.",
    }
  if (now === "restarts")
    return {
      word: "Sends after the restart",
      title:
        "Banda restarts once the Agents at work finish: it goes once Banda is back.",
    }
  return undefined
}

/** The word of a waiting message its turn could not take (#3470): it was
 * sent into the turn that ran, the Agent did not read it there, and it
 * waits for a turn of its own. In the place of Queued, so it does not
 * read as lost. */
export const NOT_READ = "Not read, queued"

/** What a waiting message says of itself, where nothing of its Thread
 * keeps it ({@link whyWaits}). */
export const waitingWord = ({ turn }: Waiting): string =>
  turn.requeued ? NOT_READ : "Queued"

/** What a Person does with a message that waits, as T3 Code offers it. */
export type QueueActions = {
  /** Sends it into the turn that runs. */
  onSendNow: (waiting: Waiting) => void
  onEdit: (waiting: Waiting, text: string) => Promise<boolean>
  onRemove: (waiting: Waiting) => void
  /** Lets a held queue go on. */
  onContinue: () => void
  /** The open editor, and where to return if Up opened it. */
  editing?: { item: ItemId; back?: () => void }
  /** Opens one to edit, or closes the one open. */
  onEditing: (item?: ItemId) => void
}

/** Runs an act named as its button says it; `undefined` when it did not
 * go (`named` and `useAct` in the session). */
type Act = <T>(what: string, run: () => Promise<T>) => Promise<T | undefined>

/** A Thread's queue, as its session hands it on: what waits, whether a
 * message sent now reaches the Agent, the commands on one that waits,
 * each the engine's, and the one open to edit. */
export function useThreadQueue(
  engine: Engine,
  project: ProjectId,
  thread: ThreadId | null,
  state: ThreadState | undefined,
  act: Act
) {
  // The waiting message open to edit, from its Edit or ↑ in the composer.
  const [editing, setEditing] = useState<QueueActions["editing"]>()
  const waits = state ? waiting(state) : []
  const last = waits.at(-1)
  const queue: QueueActions = {
    onSendNow: ({ turn }) =>
      void act("Send now", () =>
        engine.command("agents.steer", { turn: turn.id }, project)
      ),
    onEdit: async ({ turn }, text) =>
      (await act("your edit", () =>
        engine.command("agents.edit", { turn: turn.id, text }, project)
      )) !== undefined,
    onRemove: ({ turn }) =>
      void act("Remove", () =>
        engine.command("agents.withdraw", { turn: turn.id }, project)
      ),
    onContinue: () => {
      if (thread === null) return
      void act("Continue", () =>
        engine.command("agents.resume", { thread }, project)
      )
    },
    editing,
    onEditing: (item) => {
      if (item !== undefined) setEditing({ item })
      // Saving one must not close another opened while the edit went.
      else setEditing((now) => (now === editing ? undefined : now))
    },
  }
  return {
    waits,
    /** Whether a message sent now goes into the turn that runs. */
    steering: state !== undefined && steerable(state),
    /** Whether a message takes over what the Agent does by itself, sent
     * now or queued alike. */
    takesOver: state?.now === "takes_over",
    queue,
    /** Opens the last waiting message to edit, from ↑ in the composer. */
    editLast:
      last && ((back: () => void) => setEditing({ item: last.item.id, back })),
  }
}
