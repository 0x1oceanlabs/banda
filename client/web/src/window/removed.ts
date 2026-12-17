import { useEffect, useRef } from "react"
import type { KeptHosts } from "@banda/core"
import { saidNow, unsentIn } from "../registry"
import type { Entry } from "../tiling/model"

/**
 * The Panes `shown` of a Project removed while the window is open close, as
 * a deleted Task's do, by `close`: whoever removed it and from where, as
 * its machine's list says it (`KeptHosts.removed`). One that alone holds
 * words its Person typed stays, for them to take the words out. Each is
 * closed once: one the engine keeps is not asked for again.
 */
export function useRemovedClose(
  hosts: KeptHosts,
  shown: readonly Entry[] | Entry | undefined,
  close: (entry: Entry) => unknown
): void {
  const closed = useRef(new Set<string>())
  useEffect(() => {
    const look = () => {
      const removed = hosts.removed.get()
      for (const entry of [shown ?? []].flat()) {
        if (closed.current.has(entry.id)) continue
        if (!removed(entry.project) || holds(entry)) continue
        closed.current.add(entry.id)
        close(entry)
      }
    }
    look()
    return hosts.removed.subscribe(look)
  }, [hosts, shown, close])
}

/** Whether words its Person typed are in the Pane of `entry` alone: a new
 * Task's draft, or a file's text not saved yet. */
const holds = ({ id, pane }: Entry) =>
  unsentIn(pane) || saidNow().get(id)?.edits === "unsaved"
