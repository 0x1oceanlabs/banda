import { useEffect, useRef } from "react"
import type { ProjectSummary } from "@banda/contract"
import type { KeptHosts } from "@banda/core"
import type { Change } from "../tiling/arrange"
import { entries, type Workspaces } from "../tiling/model"
import { closing } from "../tiling/opening"

/**
 * The Panes of a Project removed from its machine close, as a deleted
 * Task's do: in every window that has them, whoever removed it and from
 * where, as that machine's list says it (`KeptHosts.removed`); in one
 * closed meanwhile, as it opens again. `projects` are this machine's, as
 * the hosts take them. Each Pane is closed once: one the engine keeps is
 * not asked for again.
 */
export function useRemovedClose(
  hosts: KeptHosts,
  projects: readonly ProjectSummary[],
  workspaces: Workspaces,
  change: (how: Change) => unknown,
  ready: boolean
): void {
  const closed = useRef(new Set<string>())
  useEffect(() => {
    if (!ready) return
    const look = () => {
      for (const { id, project } of entries(workspaces))
        if (!closed.current.has(id) && hosts.removed(project)) {
          closed.current.add(id)
          change(() => closing(id))
        }
    }
    look()
    return hosts.subscribe(look)
  }, [hosts, projects, workspaces, change, ready])
}
