/**
 * What the new window's one card shows (#2742, rows 35 and 37; ADR 0188):
 * the Group the focus is in, as the engine arranged it (ADR 0065, ADR
 * 0134). Its Thread stands at the left, the Agent's column, every other Pane of the
 * Group is a tab at the right, one in front. A pure reader of the
 * Tiling's workspace: it places nothing, and keeps nothing.
 */
import type { Entry, Workspace } from "../tiling/model"
import { runOf } from "../tiling/model"

export type Shown = {
  /** The Group's Thread, its Agent's column: the first Pane in it that
   * shows an Item. None for a Pane in no Group, which stands alone. */
  thread?: Entry
  /** The other Panes, in the columns' order: the card's tabs. */
  panes: readonly Entry[]
  /** Which of `panes` is in front: the one in focus, else the one its
   * column shows. */
  front: number
  /** The Pane that has the focus. */
  focus: string | undefined
}

/** What the card shows of `workspace`; none while it holds no Pane.
 * `item` says whether a Pane shows an Item (`Shows.item`). */
export function shownOf(
  workspace: Workspace,
  item: (entry: Entry) => boolean
): Shown | undefined {
  const { columns } = workspace
  const at = columns[workspace.focus]
  if (at === undefined) return undefined
  const { start, end } = runOf(columns, workspace.focus)
  const run = columns.slice(start, end)
  const thread =
    at.group === undefined
      ? undefined
      : run.flatMap((column) => column.entries).find(item)
  const panes = run.flatMap((column) =>
    column.entries.filter((entry) => entry !== thread)
  )
  const focus = at.entries[at.active]
  // In focus at the right, it is in front; with the focus on the Thread,
  // the first column of the right shows the one it showed last.
  const first = run.find((column) =>
    column.entries.some((entry) => entry !== thread)
  )
  const shows = focus !== thread ? focus : first?.entries[first.active]
  return {
    ...(thread ? { thread } : {}),
    panes,
    front: Math.max(0, shows ? panes.indexOf(shows) : 0),
    focus: focus?.id,
  }
}
