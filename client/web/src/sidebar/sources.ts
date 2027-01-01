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
 *
 * and, for the list at the Window's left alone (`useOpenPanes`), the open
 * Panes of this device's arrangement, in the order of the workspaces and
 * of each Strip: a Pane's row is the Tiling's, and what it is called the
 * Window's to say (`Naming`), and its menu the header's own
 * (`usePaneMenus`).
 *
 * A new kind of row comes in here (`border.test.ts`).
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import { type Here, sameData, sameEach } from "@banda/core"
import { useHere, useMachines } from "@banda/core/react"
import { workOf } from "@banda/ui/lib/arc-leaving"
import type { MarkState } from "@banda/ui/lib/mark-state"
import type { PaneState } from "@banda/ui/pane"
import { ownArc } from "@banda/ui/status"
import { useCallback, useContext, useDeferredValue, useMemo } from "react"
import { StoresContext, useLaterClock, useLists } from "../calls/stores"
import {
  type Named,
  type Naming,
  NamingContext,
  type PaneMenus,
  PaneMenusContext,
  useTiled,
  useTiledNow,
} from "../tiling/kept"
import {
  type Column,
  emptyNews,
  focused,
  type Workspaces,
} from "../tiling/model"
import { projectCallsOf, projectsMark } from "./model/inbox"
import { useElsewhere } from "./model/order"
import type { Open, Opened, PaneRow } from "./model/panes"
import type { Row } from "./model/rows"

export function useSources() {
  return {
    lists: useLists(),
    now: useLaterClock(),
    elsewhere: useElsewhere(),
  }
}

/** How this machine's Projects of Your turn call the Person, as their
 * cards do: the Bar's Mark shows it among the loudest (#3898). */
export const useProjectsMark = (
  projects: readonly ProjectSummary[]
): MarkState => projectsMark(projectCallsOf(projects))

/** What an item says at the moment of Undo, even if its card left
 * the list or its menu closed since the toast appeared. */
export function useItemNow() {
  const { items } = useContext(StoresContext)
  return (project: ProjectId, item: string) =>
    items.get()[project]?.find((listed) => listed.id === item)
}

/** What goes with the Arc `row` is as it is deleted, and the Arcs its work
 * may be handed on to (ADR 0227, decision 8); none for what is no Arc of
 * the Person's. */
export function useLeaves(
  row: Pick<Row, "project" | "listed">
): ReturnType<typeof workOf> | undefined {
  const lists = useLists()
  const machines = useMachines()
  return useMemo(() => {
    const arc = { project: row.project.id, listed: row.listed }
    return ownArc(arc.listed) ? workOf(lists, machines ?? [], arc) : undefined
  }, [lists, row, machines])
}

/** Each workspace's columns, top down. */
const columnsOf = (workspaces: Workspaces): readonly (readonly Column[])[] =>
  workspaces.list.map((workspace) => workspace.columns)

/** The same Panes in the same Groups: each as the Tiling holds it, which
 * a key that moves the focus keeps, whatever column it makes anew. */
const same = (
  a: readonly (readonly Column[])[],
  b: readonly (readonly Column[])[]
) =>
  a.length === b.length &&
  a.every(
    (columns, w) =>
      columns.length === b[w].length &&
      columns.every(
        (column, c) =>
          column.group === b[w][c].group &&
          (sameEach(column.entries, b[w][c].entries) ||
            sameData(column.entries, b[w][c].entries))
      )
  )

const focusOf = (workspaces: Workspaces) => focused(workspaces)?.id

/**
 * The open Panes, top down and along each Strip, each with the Task its
 * Group is (`Naming.tasks`), and the Task in focus: the one whose Pane,
 * or whose Group's, has the focus. For the list at the Window's left:
 * the counts and the small inbox list none, and read none. They follow
 * the key that moved, opened or closed one: the list waits for no key's
 * drawing (ADR 0088, decision 11). They are the same while no Pane
 * opens, goes or moves and the focus stays with one Task: a move of the
 * focus among a Task's Panes, or among those of none, works nothing out
 * again. What a Pane is called is its row's alone to draw
 * (`usePaneNamed`).
 */
export function useOpenPanes(): Opened {
  const lists = useLists()
  const columns = useDeferredValue(useTiled(columnsOf, same))
  const focus = useDeferredValue(useTiled(focusOf))
  const { shows, tasks, empty } = useContext(NamingContext)
  const all = useMemo(
    () =>
      openOf(
        columns,
        (project, thing) =>
          lists[project]?.some((one) => one.id === thing) ?? false,
        { shows, tasks }
      ),
    [columns, lists, shows, tasks]
  )
  // A new one with nothing in it has no line: "New" above the list is it.
  const open = useMemo(() => {
    const none = new Set(columns.flatMap((of) => emptyNews(of, empty)))
    return all.map((one) => one.open).filter(({ id }) => !none.has(id))
  }, [all, columns, empty])
  const task = taskIn(all, focus)
  return useMemo(() => ({ open, ...(task ? { task } : {}) }), [open, task])
}

/** What reads, as it is asked, whether the Task `thing` of `project` is
 * the one in focus, as `useOpenPanes` says it: for an act that reads it
 * once, as an archive whose Undo opens the Task again where it was in
 * front (#4281). It draws nothing again as the focus or a list changes. */
export function useInFront(): (project: ProjectId, thing: string) => boolean {
  const names = useContext(NamingContext)
  const read = useTiledNow()
  return (project, thing) => inFrontOf(read(), names, project, thing)
}

/** The front card for an archive, including from the Banda menu with
 * focus in one of the Task's other Panes (#5159). */
export function inFrontOf(
  workspaces: Workspaces,
  names: Naming,
  project: ProjectId,
  thing: string
): boolean {
  const listed = (of: ProjectId, one: string) => of === project && one === thing
  const all = openOf(columnsOf(workspaces), listed, names)
  return taskIn(all, focusOf(workspaces)) === `${project}:${thing}`
}

/** Each open Pane, with the Task it shows where an App lists it, as
 * `listed` says (`own`). */
function openOf(
  columns: readonly (readonly Column[])[],
  listed: (project: ProjectId, thing: string) => boolean,
  { shows, tasks }: Pick<Naming, "shows" | "tasks">
): { open: Open; own: string | undefined }[] {
  return columns.flatMap((workspace) => {
    const owned = tasks(workspace)
    return workspace.flatMap(({ entries, group }) =>
      entries.map(({ id, project, pane }) => {
        const thing = shows(pane)
        const of = group === undefined ? undefined : owned.get(group)
        // Its own Task, where it shows one an App lists.
        const own =
          thing !== null && listed(project, thing)
            ? `${project}:${thing}`
            : undefined
        const open: Open = {
          id,
          project,
          pane,
          shows: thing,
          ...(of ? { task: of } : {}),
        }
        return { open, own }
      })
    )
  })
}

/** The Task of the Pane `focus`: its own, or its Group's. */
function taskIn(
  all: readonly { open: Open; own: string | undefined }[],
  focus: string | undefined
): string | undefined {
  const at = all.find((one) => one.open.id === focus)
  return at && (at.own ?? at.open.task)
}

/** The thing the Pane in focus shows, by its `project:thing` key. */
const shownHere = ({ pane }: Here) =>
  pane?.subject === undefined ? null : `${pane.project}:${pane.subject}`

/**
 * Whether a Pane is the one in focus, by what it shows, as Here says the
 * Pane in focus (`Here.pane`, ADR 0087, decision 4): for a list the
 * Window hands no such word, as the new window's (ADR 0188). It follows
 * the key that moved the focus, and is the same while the focus moves
 * among Panes that show the same thing, or none.
 */
export function useCurrent(): (project: ProjectId, pane: PaneState) => boolean {
  const { shows } = useContext(NamingContext)
  const at = useDeferredValue(useHere(shownHere))
  return useCallback(
    (project, pane) => at !== null && at === `${project}:${shows(pane)}`,
    [at, shows]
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

/** The Pane menu of an open Pane by its id: its header's own rows, which
 * the Window gives (`PaneMenus`). */
export function usePaneMenus(): PaneMenus {
  return useContext(PaneMenusContext)
}
