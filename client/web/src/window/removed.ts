import { useEffect, useRef } from "react"
import type { KeptHosts } from "@banda/core"
import { saidNow, unsentIn } from "../registry"
import type { Change } from "../tiling/arrange"
import { entries, type Entry, type Workspaces } from "../tiling/model"
import { closing } from "../tiling/opening"
import type { useDrawer } from "./Drawer"

/**
 * The Panes of a Project removed while the Window is open close, as a
 * deleted Task's do: in every window that has them, whoever removed it and
 * from where, as its machine's list says it (`KeptHosts.removed`); the
 * drawer's too. One that alone holds words its Person typed stays, for
 * them to take the words out. Each is closed once: one the engine keeps is
 * not asked for again.
 */
export function useRemovedClose(
  hosts: KeptHosts,
  workspaces: Workspaces,
  change: (how: Change) => unknown,
  ready: boolean,
  { drawn, close }: Pick<ReturnType<typeof useDrawer>, "drawn" | "close">
): void {
  const closed = useRef(new Set<string>())
  useEffect(() => {
    if (!ready) return
    const look = () => {
      const removed = hosts.removed.get()
      const goes = (entry: Entry) => removed(entry.project) && !holds(entry)
      for (const entry of entries(workspaces)) {
        const { id } = entry
        if (closed.current.has(id) || !goes(entry)) continue
        closed.current.add(id)
        change(() => closing(id))
      }
      if (drawn && goes(drawn)) close()
    }
    look()
    return hosts.removed.subscribe(look)
  }, [hosts, workspaces, change, ready, drawn, close])
}

/** Whether words its Person typed are in the Pane of `entry` alone: a new
 * Task's draft, or a file's text not saved yet. */
const holds = ({ id, pane }: Entry) =>
  unsentIn(pane) || saidNow().get(id)?.edits === "unsaved"
