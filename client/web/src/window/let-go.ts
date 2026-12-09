/**
 * A Pane that leaves every workspace lets its module let go of what this
 * device keeps for it, as the browser's views; one moved, or drawn still,
 * has not left. What its Project's engine keeps, that engine lets go of
 * by itself as the workspaces say the Pane left, as a terminal its shell
 * (P1-8); for another machine's Project the Window still asks it, until
 * P1-8b (#2751).
 */
import { useEffect, useRef } from "react"
import { type KeptHosts, paneHost } from "@banda/core"
import type { useEngineOf } from "@banda/core/react"
import { closedOf, identityOf, keptAway } from "../registry"
import { left, type Workspaces } from "../tiling/model"

export function useLetsGo(
  standing: Workspaces,
  engineOf: ReturnType<typeof useEngineOf>,
  kept: KeptHosts
): void {
  const before = useRef(standing)
  useEffect(() => {
    for (const entry of left(before.current, standing, identityOf))
      closedOf(
        () => engineOf(entry.project, entry.pane),
        entry,
        kept.hostOf(entry.project, paneHost(entry.pane)) === undefined,
        keptAway(kept, entry)
      )
    before.current = standing
  }, [engineOf, kept, standing])
}
