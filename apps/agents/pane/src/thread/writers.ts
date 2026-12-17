import { useMemo } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import {
  decodeFact,
  type ListedThread,
  type ThreadList,
} from "@banda/contract/agents"
import { type Source, useLive } from "@banda/ui/hooks/use-live"
import { type Listing } from "./state"
import { applyThreads, threadsSource } from "../list/list"

/** The list as `useWriters` follows it. Who writes stays as a rewind
 * leaves it, so it is not read again; but for this Thread's own row as it
 * becomes an Arc, a Task again, or hears other Projects, which only the
 * engine says (#3912). */
export function writersSource(
  engine: Engine,
  project: ProjectId,
  thread: string
): Source<ThreadList> {
  const list = threadsSource(engine, project)
  return {
    ...list,
    apply: (state, event) =>
      event.subject === thread && decodeFact(event)?.kind === "thread.kind"
        ? list.apply(state, event)
        : applyThreads(state, event),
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
