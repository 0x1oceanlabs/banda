/**
 * The open Panes the sidebar lists (ADR 0143, decision 3): each thing
 * stands in it once. A Pane that shows a Task is that Task's row already;
 * every other one stands in the last section, "Panes", in the order of
 * the workspaces and of each Strip. Pure. What each is called is the
 * Window's to say, where its row is drawn (`Named`).
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { Lists, PaneState } from "@banda/ui/pane"

/** An open Pane as its source gives it: its id on the workspaces, its
 * Project, what it is, and the one thing it shows, as an Item's id; none
 * for a terminal. */
export type Open = {
  id: string
  project: ProjectId
  pane: PaneState
  shows: string | null
}

/** A Pane's row: the Pane, and its Project as the list signs it, where
 * this machine has it. */
export type PaneRow = Pick<Open, "id" | "project" | "pane"> & {
  summary?: ProjectSummary
}

/** The key of a Pane's row among the list's stops. */
export const paneKey = (id: string): string => `pane:${id}`

/** The rows of the open Panes that are no Task's, in their order: one
 * whose Item an App lists is left out, as it is that Task's row. */
export function panesOf(
  open: readonly Open[],
  lists: Lists,
  projects: readonly ProjectSummary[]
): PaneRow[] {
  return open.flatMap(({ id, project, pane, shows }) => {
    if (shows !== null && lists[project]?.some((one) => one.id === shows))
      return []
    const summary = projects.find((known) => known.id === project)
    return [{ id, project, pane, ...(summary ? { summary } : {}) }]
  })
}
