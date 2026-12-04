/**
 * What the sidebar's rows are made of (ADR 0143, decision 4): the one
 * place in `sidebar/` that reads the Window's stores for them, so the
 * list, the counts and the small inbox are given the same. The sidebar
 * decides nothing of what it reads here:
 *
 *   lists      what every module lists of each Project, as its App says
 *              (`Lists`): a Task's row is its App's
 *   now        the Later clock, by which a row's standing is read
 *   elsewhere  the other machines whose Projects the order places
 *   putOff     this machine's Projects whose trust the Person put off on
 *              this device
 *
 * and, for the list at the Window's left alone (`useOpenPanes`), the open
 * Panes of this device's arrangement, in the order of the workspaces and
 * of each Strip: a Pane's row is the Tiling's, and what it is called the
 * Window's to say (`Naming`).
 *
 * A new kind of row comes in here (`border.test.ts`).
 */
import { sameData, sameEach } from "@banda/core"
import { useCallback, useContext, useDeferredValue, useMemo } from "react"
import { useLaterClock, useLists } from "../calls/stores"
import { type Named, NamingContext, useTiled } from "../tiling/kept"
import { type Entry, focused, type Workspaces } from "../tiling/model"
import { useNotNow } from "../trust/not-now"
import { useElsewhere } from "./model/order"
import type { Open, PaneRow } from "./model/panes"

export function useSources() {
  return {
    lists: useLists(),
    now: useLaterClock(),
    elsewhere: useElsewhere(),
    putOff: useNotNow(),
  }
}

/** Every Pane the workspaces hold, top down and along each Strip. */
const held = (workspaces: Workspaces): readonly Entry[] =>
  workspaces.list.flatMap((workspace) =>
    workspace.columns.flatMap((column) => column.entries)
  )

/** The same Panes: each as the Tiling holds it, which a key that moves
 * the focus keeps and compares no args; else by what they are. */
const same = (a: readonly Entry[], b: readonly Entry[]) =>
  sameEach(a, b) || sameData(a, b)

/**
 * The open Panes, for the list at the Window's left: the counts and the
 * small inbox list none, and read none. They are the same while none
 * opens, goes, moves or shows another thing: never anew as the focus
 * moves among them, nor as one is named anew, which its row alone draws
 * (`usePaneNamed`).
 */
export function useOpenPanes(): readonly Open[] {
  // After the key that moved, opened or closed one: the list waits for
  // no key's drawing (ADR 0088, decision 11).
  const entries = useDeferredValue(useTiled(held, same))
  const { shows } = useContext(NamingContext)
  return useMemo(
    () =>
      entries.map(({ id, project, pane }) => ({
        id,
        project,
        pane,
        shows: shows(pane),
      })),
    [entries, shows]
  )
}

/** What the Window calls the Pane of `row` now (`Naming`), drawn again
 * only as that Pane says another name. */
export function usePaneNamed(row: PaneRow): Named {
  return useContext(NamingContext).useNamed(row)
}

/** Whether the Pane `id` has the focus, drawn again only as that turns,
 * and after the key that turned it: its row waits for no key's drawing
 * (ADR 0088, decision 11). */
export function useInFocus(id: string): boolean {
  return useDeferredValue(
    useTiled(
      useCallback(
        (workspaces: Workspaces) => focused(workspaces)?.id === id,
        [id]
      )
    )
  )
}
