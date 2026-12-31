/**
 * The Item a Pane shows, as what fills its header's Slot reads it (ADR
 * 0082, decisions 8 and 9; ADR 0087, decision 5): the Slot gives the Pane
 * alone, and its App finds its own Item here, by selector, so it is drawn
 * again only as that Item changes. The Window gives what the Apps list
 * (`ItemsContext`); a popped-out Pane's window gives none, so there no
 * Item is found. It stands in the kit until B7a gives the Item a store of
 * its own in `@banda/core/react`.
 */
import { createContext, useCallback, useContext } from "react"
import type { ProjectId } from "@banda/contract"
import { type Readable, useStore } from "@banda/core/react"
import { byPlace } from "../lib/arc-place"
import type { Listed, Lists } from "../pane"
import { mayChange, noArcYet, ownArc } from "../status"

const NONE: Lists = {}

/** What the Apps list, as the Window keeps it; nothing where the window
 * gives none. */
export const ItemsContext = createContext<Readable<Lists>>({
  get: () => NONE,
  subscribe: () => () => undefined,
})

/** What `project`'s Apps list as `thing`, drawn again only as it changes;
 * none for no thing, or one no App lists. */
export function useItem(
  project: ProjectId,
  thing: string | null
): Listed | undefined {
  const select = useCallback(
    (lists: Lists) =>
      thing ? lists[project]?.find((listed) => listed.id === thing) : undefined,
    [project, thing]
  )
  return useStore(useContext(ItemsContext), select)
}

/** {@link noArcYet} of what this window lists, looked for only while
 * `asked`; none while no Project is listed, as no one knows then: a window
 * that just started, or one that is given no Items. */
export const useNoArcYet = (asked = true): boolean | undefined =>
  useStore(useContext(ItemsContext), asked ? noArcIn : notAsked)
const noArcIn = (lists: Lists) =>
  Object.keys(lists).length === 0 ? undefined : noArcYet(lists)
const notAsked = () => undefined

/** A Task an Agent started, and the Project that has it. */
export type Started = { project: ProjectId; listed: Listed }

/** Every Item of `lists`, with its Project. */
export const all = (lists: Lists): Started[] =>
  Object.entries(lists).flatMap(([project, items]) =>
    (items ?? []).map((listed) => ({ project: project as ProjectId, listed }))
  )

/** The Tasks the Agent of Thread `thread` started, of all `lists` tell, in
 * every Project and on every machine; none while nothing lists `thread`
 * itself, as before its list was read: then no one knows yet. */
export function startedBy(lists: Lists, thread: string): Started[] | undefined {
  const items = all(lists)
  if (!items.some(({ listed }) => listed.id === thread)) return undefined
  // What another App lists on a Task is that Task's row, not a Task.
  return items.filter(
    ({ listed }) => listed.parent === thread && listed.on === undefined
  )
}

const sameStarted = (
  a: readonly Started[] | null | undefined,
  b: readonly Started[] | null | undefined
): boolean =>
  a === b ||
  (!!a &&
    !!b &&
    a.length === b.length &&
    a.every(
      ({ project, listed }, i) =>
        project === b[i]!.project && listed === b[i]!.listed
    ))

/** What {@link startedBy} says of `thread` in this window, drawn again only
 * as one of them changes: an App reads what the Thread it names started,
 * never every Item. `null` where the window gives no Items; with no
 * `thread`, none, and no list is read for it. */
export function useStarted(
  thread: string | null
): readonly Started[] | null | undefined {
  const select = useCallback(
    (lists: Lists) =>
      lists === NONE
        ? null
        : thread === null
          ? undefined
          : startedBy(lists, thread),
    [thread]
  )
  return useStore(useContext(ItemsContext), select, sameStarted)
}

/** The Person's Arcs in `lists` that take words now: neither archived nor on
 * a machine that is away, in their order. */
export const arcsIn = (lists: Lists): Started[] =>
  all(lists)
    .filter(
      ({ listed }) =>
        ownArc(listed) && !listed.archived && !listed.away && mayChange(listed)
    )
    .toSorted((a, b) => byPlace(a.listed, b.listed))

/** {@link arcsIn} of this window, drawn again only as one of them changes;
 * looked for only while `asked`. */
export const useArcs = (asked: boolean): readonly Started[] =>
  useStore(useContext(ItemsContext), asked ? arcsIn : noArcs, sameStarted)
const NO_ARCS: readonly Started[] = []
const noArcs = () => NO_ARCS

/** The title of the Task `thread` of another machine than `host`, a
 * Pane's own (none: this one), as `lists` have it; none where no other
 * machine than that lists it as a Task, or its Person archived it, as an
 * engine's cards leave those out. */
export function titleElsewhere(
  lists: Lists,
  thread: string,
  host: string | undefined
): string | undefined {
  for (const listed of Object.values(lists)) {
    const one = listed.find(
      (one) =>
        one.id === thread &&
        one.host !== host &&
        !one.archived &&
        one.on === undefined
    )
    if (one) return one.title
  }
  return undefined
}

/** What {@link titleElsewhere} says of `thread` in this window, drawn again
 * only as the title changes: an App that names a Task by its ID alone,
 * which its engine does not find, reads its title, never its Item. None for
 * no Task, or where the window gives no Items. */
export function useTitleElsewhere(
  thread: string | null,
  host: string | undefined
): string | undefined {
  const select = useCallback(
    (lists: Lists) =>
      thread ? titleElsewhere(lists, thread, host) : undefined,
    [thread, host]
  )
  return useStore(useContext(ItemsContext), select)
}
