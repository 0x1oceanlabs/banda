import { useMemo } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import {
  decodeFact,
  heardRow,
  type ListedThread,
  type ThreadList,
  withOwn,
} from "@banda/contract/agents"
import { type Source, useLive } from "@banda/ui/hooks/use-live"
import { type Listing } from "./state"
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
      if (event.subject === thread && fact?.kind === "thread.kind")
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
      const row = was && withOwn(fact.payload.row, was)
      return row
        ? { ...state, tasks: placed(state.tasks, row), at: event.seq }
        : list.apply(state, event)
    },
  }
}

/** The Project's other Threads by their Agents' IDs, as the sidebar follows
 * them, so a message from one names it as it is now; and this Thread's own
 * Agent, so a message from one the list no longer has still says so. */
export function useWriters(
  engine: Engine,
  project: ProjectId,
  thread: string | null
): Listing {
  const source = useMemo(
    () => (thread === null ? null : writersSource(engine, project, thread)),
    [engine, project, thread]
  )
  const live = useLive(engine, project, source)
  const threads = live.state === "ready" ? live.view.tasks : undefined
  return useMemo(() => {
    const listing: {
      threads: Map<string, ListedThread>
      self?: string
      own?: ListedThread
    } = {
      threads: new Map(),
    }
    for (const one of threads ?? []) {
      if (one.id === thread) {
        listing.self = one.agent
        listing.own = one
      } else listing.threads.set(one.agent, one)
    }
    return listing
  }, [threads, thread])
}
