/**
 * The Window supplies a stable port over its items and calls stores
 * (`window/shows.ts`). The card and Overview select only whether each
 * Pane shows an Item and how it calls (ADR 0088, decision 7).
 */
import { useCallback, useMemo } from "react"
import { sameEach, useSelected } from "@banda/core/react"
import type { Chime } from "@banda/ui/sound"
import type { Entry, Workspace } from "./model"

export type Shows = {
  /** Whether an App lists what an entry's Pane shows: its header then
   * has an Item's places for its Project and its title. */
  item: (entry: Entry) => boolean
  /** How the Thread an entry's Pane shows calls the Person, if it does. */
  called: (entry: Entry) => Chime | undefined
  /** Calls `listener` when any may have changed; returns how to stop. */
  subscribe: (listener: () => void) => () => void
}

/**
 * What `shows` says of each Pane of `entries`, flat: whether it shows an
 * Item, then how it calls. They are plain values, so a selection of them
 * stays the same while they do, even if a title or a Mark changes.
 */
export function shownIn(
  shows: Shows,
  entries: readonly Entry[]
): (boolean | Chime | undefined)[] {
  return entries.flatMap((entry) => [shows.item(entry), shows.called(entry)])
}

/** Read the Panes together and redraw when an Item appears, disappears
 * or changes how it calls. */
export function useShows(
  shows: Shows,
  workspace: Pick<Workspace, "columns">
): Pick<Shows, "item" | "called"> {
  const entries = useMemo(
    () => workspace.columns.flatMap((column) => column.entries),
    [workspace]
  )
  const read = useCallback(() => shownIn(shows, entries), [shows, entries])
  const shown = useSelected(shows.subscribe, read, sameEach)
  return useMemo(() => {
    const at = new Map(entries.map((entry, i) => [entry.id, 2 * i]))
    const of = (entry: Entry, side: 0 | 1) => {
      const i = at.get(entry.id)
      return i === undefined ? undefined : shown[i + side]
    }
    return {
      item: (entry) => of(entry, 0) === true,
      called: (entry) => of(entry, 1) as Chime | undefined,
    }
  }, [entries, shown])
}

/** Whether an App lists what `entry`'s Pane shows, drawn again only as
 * that changes: what a Pane alone, as the drawer's, reads. */
export function useItemShown(shows: Shows, entry: Entry | undefined): boolean {
  const read = useCallback(
    () => (entry ? shows.item(entry) : false),
    [shows, entry]
  )
  return useSelected(shows.subscribe, read)
}
