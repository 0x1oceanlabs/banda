/**
 * The overview over the window (Alt+O), an area of the Window's root:
 * the new window's, its Tasks as cards (`next/Overview.tsx`), or the old
 * one's, its workspaces as strips (`tiling/Overview.tsx`). It is drawn
 * after the pages' layer, as every cover is, so a page never lies over it
 * by the order alone (#4418). An area of its own, as the Window's root
 * keeps only its areas (`web-window-lines`).
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import { type ComponentType, useEffect } from "react"
import { across, focusEntry, type Gone } from "../tiling/model"
import { Overview as Strips } from "../tiling/Overview"
import type { Frame } from "../tiling/PaneFrame"
import type { Shows } from "../tiling/shows"
import type { useTiling } from "../tiling/useTiling"
import type { OverviewShown } from "./overview"

type Tiling = ReturnType<typeof useTiling>

export function Overviews({
  ready,
  next,
  tasks: Tasks,
  shown,
  workspaces,
  change,
  projectOf,
  strict,
  gone,
  shows,
  frame,
  onGo,
}: {
  /** The Tiling drew its workspaces: before, there is nothing to show. */
  ready: boolean
  /** The new window's, or the old one's. */
  next: boolean
  /** The new window's overview, which only the Window's root takes
   * (`architecture.test.ts`). */
  tasks: ComponentType<{
    workspaces: Tiling["workspaces"]
    shows: Shows
    projectOf: (project: ProjectId) => ProjectSummary | undefined
    frame: Frame
    onClose: () => void
  }>
  shown: OverviewShown
  workspaces: Tiling["workspaces"]
  change: Tiling["change"]
  projectOf: (project: ProjectId) => ProjectSummary | undefined
  strict: boolean
  gone: Gone
  shows: Shows
  frame: Frame
  /** Goes to workspace `id`. */
  onGo: (id: string) => void
}) {
  const { overviewState, overview, closeOverview, leftOverview } = shown
  // The new one has no move away: closing, it is gone at once.
  const leaving = next && overviewState === "closing"
  useEffect(() => {
    if (leaving) leftOverview()
  }, [leaving, leftOverview])
  if (!ready) return null
  if (next)
    return (
      overviewState === "open" && (
        <Tasks
          workspaces={workspaces}
          shows={shows}
          projectOf={projectOf}
          frame={frame}
          onClose={closeOverview}
        />
      )
    )
  return (
    overview && (
      <Strips
        open={overviewState === "open"}
        onExited={leftOverview}
        workspaces={workspaces}
        projectOf={projectOf}
        strict={strict}
        gone={gone}
        shows={shows}
        frame={frame}
        onPick={(entry) => change((w) => focusEntry(w, entry))}
        onArrow={(direction) => change((w) => across(w, direction))}
        onGo={onGo}
        onClose={closeOverview}
      />
    )
  )
}
