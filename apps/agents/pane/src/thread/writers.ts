import { useEffect, useMemo } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import {
  decodeFact,
  heardRow,
  type ListedThread,
  type ThreadList,
  withOwn,
} from "@banda/contract/agents"
import { type Live, type Source, useLive } from "@banda/ui/hooks/use-live"
import type { Listing, ThreadState } from "./state"
import { withCan } from "./turns"
import { applyThreads, placed, threadsSource } from "../list/list"

/** The list as `useWriters` follows it. Who writes stays as a rewind
 * leaves it, so it is not read again; but for this Thread's own row as it
 * becomes an Arc, a Task again, or hears other Projects, which only the
 * engine says (#3912), and each row an engine says whole. */
export function writersSource(
  engine: Engine,
  project: ProjectId,
  thread: string
): Source<ThreadList> {
  const list = threadsSource(engine, project)
  return {
    ...list,
    apply: (state, event) => {
      const fact = decodeFact(event)
      // This Thread's dock follows Close and Reopen, even when another
      // Person did it: their rights are not this reader's (#3425).
      if (
        event.subject === thread &&
        (fact?.kind === "thread.kind" ||
          fact?.kind === "thread.archived" ||
          fact?.kind === "thread.unarchived" ||
          fact?.kind === "thread.stands")
      )
        return list.apply(state, event)
      if (!state.rows) return applyThreads(state, event)
      // From an engine that says each row whole (P4-5): who writes is the
      // Task's part of a row, so a held row is put as it is said, even
      // where the list reads its own; a new one is read, and no mark
      // moves a writer.
      const heard = heardRow(state, event)
      if (typeof heard !== "object") return state
      if (!("read" in heard)) return list.apply(state, event)
      if (fact?.kind !== "thread.listed") return state
      const was = state.tasks.find((task) => task.id === heard.read)
      // An Arc's own row is read: its desk says what its Agent meant by
      // each thing it waits on, which only the reader's read has (#5598).
      if (heard.read === thread && was?.kind === "arc")
        return list.apply(state, event)
      const row = was && withOwn(fact.payload.row, was)
      return row
        ? { ...state, tasks: placed(state.tasks, row), at: event.seq }
        : list.apply(state, event)
    },
  }
}

/** Whether a Thread is an Arc, and what its chat calls who speaks in it: an
 * Arc by its own title, a Task by its `harness`. `own` is its own page or its
 * row in the Project's list, the first to come: until then it is drawn as a
 * Task (#3888). */
export function calledOf(
  own: Pick<ListedThread, "kind" | "title"> | undefined,
  harness: string
): { ofArc: boolean; called: string } {
  const ofArc = own?.kind === "arc"
  return { ofArc, called: ofArc ? own.title || "Arc" : harness }
}

/** The Project's other Threads by their Agents' IDs, as the sidebar follows
 * them, so a message from one names it as it is now; and this Thread's own
 * Agent, so a message from one the list no longer has still says so. */
export function useWriters(
  engine: Engine,
  project: ProjectId,
  thread: string | null,
  chat: Live<ThreadState>
): Listing {
  // A side chat has no row. Its Task's Close and Reopen govern both
  // chats, but the Task's writer and Later are still its own.
  const task = chat.state === "ready" ? (chat.view.sideOf ?? thread) : thread
  const source = useMemo(
    () => (task === null ? null : writersSource(engine, project, task)),
    [engine, project, task]
  )
  const live = useLive(engine, project, source)
  const threads = live.state === "ready" ? live.view.tasks : undefined
  const { writers, open } = useMemo(() => {
    const others = new Map<string, ListedThread>()
    const listing: Listing = { threads: others }
    let open = false
    for (const one of threads ?? []) {
      if (one.id === task) {
        if (one.archived?.by !== undefined) listing.closed = one
        else open = true
      }
      if (one.id === thread) {
        listing.self = one.agent
        listing.own = one
      } else others.set(one.agent, one)
    }
    return { writers: listing, open }
  }, [threads, thread, task])

  // Rewind is left out of thread.can. Work it out on Reopen and on
  // each fresh read of an open chat: Reopen may have fallen between
  // reading the chat (closed) and its Task's row (already open). Every
  // turn: a page read while it was closed says none of its own.
  const change = chat.state === "ready" ? chat.change : undefined
  useEffect(() => {
    if (!open) return
    change?.((state) =>
      // An older engine has no Close.
      state.now === undefined ? state : withCan(state)
    )
  }, [open, change])
  return writers
}
