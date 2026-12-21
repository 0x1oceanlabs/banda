/**
 * What Files' Panes of a Project share for Follow (ADR 0073, decision 9),
 * in this window: when the Person last pressed a key or clicked in one,
 * and what they hold there (text or lines picked, a comment being
 * written).
 */
import { useEffect } from "react"
import type { ProjectId } from "@banda/contract"

/** When the Person last pressed a key or clicked in a Files Pane, by
 * Project. */
const worked = new Map<ProjectId, number>()
/** What each Pane holds now, by Project. */
const holds = new Map<ProjectId, Set<object>>()

/** The Person pressed a key or clicked in a Files Pane of `project`. */
export function workedIn(project: ProjectId): void {
  worked.set(project, Date.now())
}

/** When the Person last worked in `project`'s Files Panes. */
export function workedAt(project: ProjectId): number | null {
  return worked.get(project) ?? null
}

/** Whether the Person holds something in `project`'s Files Panes: lines
 * picked or a comment written, or text picked in one. */
export function holding(project: ProjectId): boolean {
  if ((holds.get(project)?.size ?? 0) > 0) return true
  const picked = document.getSelection()
  if (!picked || picked.isCollapsed) return false
  const at = picked.anchorNode
  const element = at instanceof Element ? at : at?.parentElement
  return element?.closest(`[data-files="${project}"]`) != null
}

/** Says, while `held`, that a Pane of `project` holds something. */
export function useHolding(project: ProjectId, held: boolean): void {
  useEffect(() => {
    if (!held) return
    const one = {}
    const all = holds.get(project) ?? new Set()
    holds.set(project, all.add(one))
    return () => {
      all.delete(one)
    }
  }, [project, held])
}
