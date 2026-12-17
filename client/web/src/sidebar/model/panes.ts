/**
 * The open Panes the sidebar lists (ADR 0143, decision 3): each thing
 * stands in it once. A Pane that shows a Task is that Task's row already.
 * A Pane of a Task's Group stands with that Task's card, where the tab
 * draws it: as rows under it for the Task in focus, as icons on it for
 * any other. Every other one stands in the last section, "Panes", in the
 * order of the workspaces and of each Strip. Pure. What each is called is the
 * Window's to say, where its row is drawn (`Named`).
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { Draft, Lists, PaneState } from "@banda/ui/pane"
import type { Item } from "./flat"
import { rowKey } from "./rows"

/** An open Pane as its source gives it: its id on the workspaces, its
 * Project, what it is, and the one thing it shows, as an Item's id: a
 * Task, or what is none, as a terminal's own; none for a Pane of no one
 * thing. */
export type Open = {
  id: string
  project: ProjectId
  pane: PaneState
  shows: string | null
  /** The Task its Group is, as that Task's `project:thing` key. */
  task?: string
  /** What it is a draft of, where the list has a line for it. */
  draft?: Draft
}

/** The open Panes, and the Task in focus: the one whose Pane, or whose
 * Group's, has the focus, by its `project:thing` key. */
export type Opened = { open: readonly Open[]; task?: string }

/** A Pane's row: the Pane, and its Project as the list signs it, where
 * this machine has it. */
export type PaneRow = Pick<Open, "id" | "project" | "pane" | "task"> & {
  summary?: ProjectSummary
}

/** What the open Task's Panes are folded by, in the list's view. */
export const blockKey = (task: string): string => `open:${task}`

/** The key of a Pane's row among the list's stops. */
export const paneKey = (id: string): string => `pane:${id}`

/** The rows of the open Panes that are no Task's, in their order: one
 * whose Item an App lists is left out, as it is that Task's row. */
export function panesOf(
  open: readonly Open[],
  lists: Lists,
  projects: readonly ProjectSummary[]
): PaneRow[] {
  return open.flatMap(({ id, project, pane, shows, task }) => {
    if (shows !== null && lists[project]?.some((one) => one.id === shows))
      return []
    const summary = projects.find((known) => known.id === project)
    return [
      {
        id,
        project,
        pane,
        ...(task ? { task } : {}),
        ...(summary ? { summary } : {}),
      },
    ]
  })
}

/**
 * `items` with the Panes of each Task's Group at its card: under the card
 * of `focus`, the Task in focus, as stops of their own; on any other, for
 * the card to draw as icons. `loose` are the rest, a Task's Panes whose
 * card the tab does not draw among them: the section "Panes". In
 * sections, where the list gives what it has `folded`, that Task is open:
 * its Panes stand at once under its card, one block with it, unless the
 * Person folded them, and no child at work comes between.
 */
export function withPanes(
  items: readonly Item[],
  rows: readonly PaneRow[],
  focus: string | undefined,
  folded?: ReadonlySet<string>
): { items: Item[]; loose: PaneRow[] } {
  const owned = new Map<string, PaneRow[]>()
  for (const row of rows)
    if (row.task) owned.set(row.task, [...(owned.get(row.task) ?? []), row])
  const drawn = new Set<string>()
  const placed: Item[] = []
  // The rows that wait for the card in focus's children at work to pass:
  // they stand under its family, never between it and a child.
  let under: Item[] = []
  for (const item of items) {
    const child =
      item.kind === "card"
        ? item.entry.child?.under === true
        : item.piece.kind === "more" && item.piece.of === "children"
    if (!child) {
      placed.push(...under)
      under = []
    }
    const key = item.kind === "card" ? rowKey(item.entry.row) : undefined
    const panes = key === undefined ? undefined : owned.get(key)
    const open = folded !== undefined && key === focus
    // Once: a Task drawn twice keeps its Panes at its first card.
    if (
      item.kind !== "card" ||
      key === undefined ||
      drawn.has(key) ||
      !(panes || open)
    ) {
      placed.push(item)
      continue
    }
    drawn.add(key)
    if (open) {
      const shut = folded.has(blockKey(key))
      placed.push({ ...item, open: panes ? { folded: shut } : {} })
      if (panes && !shut) placed.push(...rowsUnder(item, panes, "block"))
    } else if (key !== focus) placed.push({ ...item, panes })
    else {
      placed.push(item)
      under = rowsUnder(item, panes ?? [], true)
    }
  }
  placed.push(...under)
  return {
    items: placed,
    loose: rows.filter((row) => !row.task || !drawn.has(row.task)),
  }
}

/** `panes` as rows under the card `item`, in its region. */
export function rowsUnder(
  { region, place, host }: Item,
  panes: readonly PaneRow[],
  under: true | "block"
): Item[] {
  return panes.map((pane): Item => ({
    kind: "piece",
    key: paneKey(pane.id),
    region,
    ...(place === undefined ? {} : { place }),
    ...(host === undefined ? {} : { host }),
    piece: { kind: "pane", key: paneKey(pane.id), pane, under },
  }))
}
