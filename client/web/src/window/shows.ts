/**
 * What the Tiling reads of what the Apps list and of what calls the
 * Person (`tiling/shows.ts`), from the Window's stores: the one place an
 * Item becomes what the Tiling sees of it. The sidebar asks `groupTasks`
 * separately for the Tasks that own each Group's Panes.
 */
import type { ProjectId } from "@banda/contract"
import { sameData } from "@banda/core"
import type { Lists, PaneState } from "@banda/ui/pane"
import { listedIn, type Stores } from "../calls/stores"
import { type Owner, ownersOf } from "../tiling/groups"
import { type Column, isShowing } from "../tiling/model"
import type { Shows } from "../tiling/shows"

/** The Tiling's port to `stores`, the same for the Window's life, with
 * `showsOf` saying what a Pane shows (the registry's). */
export function tilingShows(
  stores: Stores,
  showsOf: (pane: PaneState) => string | null
): Shows {
  return {
    item: (entry) => listedIn(stores.items.get(), entry, showsOf) !== undefined,
    called: (entry) =>
      stores.calls.get().list.find((call) => isShowing(entry, call, showsOf))
        ?.chime,
    // The calls follow every change of the items, so it hears them alone.
    subscribe: stores.calls.subscribe,
  }
}

/**
 * `pane` of `project` as its App lists it in `lists`, where it came by its
 * name alone (`namedOf`), as from a chat of another machine: so it has its
 * title before its machine is read, or while that is away (#4904). Any
 * other stays, as does one whose Item opens another kind of Pane.
 */
export function asListed(
  lists: Lists,
  project: ProjectId,
  pane: PaneState,
  showsOf: (pane: PaneState) => string | null,
  namedOf: (pane: PaneState) => PaneState | undefined
): PaneState {
  const listed = listedIn(lists, { project, pane }, showsOf)?.pane
  return listed?.kind === pane.kind && sameData(pane, namedOf(pane))
    ? listed
    : pane
}

/**
 * The Task each Group of `columns` is, by the Group's id, as its
 * `project:thing` key: the Item of the Group's owner, as the Tiling says
 * who that is (`ownersOf`). A Group with no listed owner has no Task
 * in the sidebar (ADR 0143, decision 3).
 */
export function groupTasks(
  lists: Lists,
  columns: readonly Column[],
  showsOf: (pane: PaneState) => string | null
): ReadonlyMap<string, string> {
  // Where each owner was found: its Group's Pane's Project, where its
  // Item is looked for first, as two Projects may list one Agent.
  const found = new Map<Owner, string>()
  const owners = ownersOf(columns, (entry) => {
    const owner = listedIn(lists, entry, showsOf)?.agent
    if (owner !== undefined && !found.has(owner))
      found.set(owner, entry.project)
    return owner
  })
  const tasks = new Map<string, string>()
  for (const [group, owner] of owners) {
    const first = found.get(owner)
    const projects = Object.keys(lists).sort(
      (a, b) => Number(b === first) - Number(a === first)
    )
    for (const project of projects) {
      const item = lists[project as ProjectId]?.find(
        (one) => one.agent === owner
      )
      if (!item) continue
      tasks.set(group, `${project}:${item.id}`)
      break
    }
  }
  return tasks
}
