/**
 * What the Tiling reads of what the Apps list and of what calls the
 * Person (`tiling/shows.ts`), from the Window's stores: the one place an
 * Item becomes what the Tiling sees of it. A Pane shows an Item when its
 * App lists what it shows. A Group's owner is the Agent a Thread's Item
 * names, and that owner's Mark gives the Group its state, its title the
 * Group's name. After B7a `item@1`'s owner takes the Agent's place here,
 * and the Tiling stays as it is (ADR 0087).
 */
import type { ProjectId } from "@banda/contract"
import { sameData } from "@banda/core"
import { groupState } from "@banda/ui/components/banda-mark"
import type { Listed, Lists, PaneState } from "@banda/ui/pane"
import { listedIn, type Stores } from "../calls/stores"
import { ownersOf } from "../tiling/groups"
import { type Column, type Entry, isShowing } from "../tiling/model"
import type { Owner, Shows } from "../tiling/shows"

/** The Tiling's port to `stores`, the same for the Window's life, with
 * `showsOf` saying what a Pane shows (the registry's). */
export function tilingShows(
  stores: Stores,
  showsOf: (pane: PaneState) => string | null
): Shows {
  const listed = (entry: Entry) => listedIn(stores.items.get(), entry, showsOf)
  // Each owner's Item, worked out again only as the lists change.
  let indexed: { lists: Lists; owners: ReadonlyMap<Owner, Listed> } | undefined
  const ownersNow = () => {
    const lists = stores.items.get()
    if (indexed?.lists !== lists) indexed = { lists, owners: ownersIn(lists) }
    return indexed.owners
  }
  return {
    item: (entry) => listed(entry) !== undefined,
    owner: (entry) => listed(entry)?.agent,
    mark: (owner) => {
      const item = ownersNow().get(owner)
      return item && { state: groupState(item.mark), name: item.title }
    },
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

/** Each owner's Item in `lists`, by the owner it names: one for each
 * Agent, this machine's first, as the items hold them. */
function ownersIn(lists: Lists): ReadonlyMap<Owner, Listed> {
  const owners = new Map<Owner, Listed>()
  for (const listed of Object.values(lists).flat())
    if (listed.agent !== undefined && !owners.has(listed.agent))
      owners.set(listed.agent, listed)
  return owners
}

/**
 * The Task each Group of `columns` is, by the Group's id, as its
 * `project:thing` key: the Item of the Group's owner, as the Tiling says
 * who that is (`ownersOf`), so the sidebar lists a Group's Panes with the
 * Task whose Mark colours the Group (ADR 0143, decision 3). None for a
 * Group no listed Item owns.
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
