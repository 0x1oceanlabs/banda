/**
 * What the Window's `open` does with a Pane, and what it sees of a thing
 * (`sight`): asked by an action, a module, a tile or the Person.
 */
import { inFront } from "@banda/ui/hooks/use-in-front"
import type { WindowApi } from "@banda/ui/module"
import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { besideOf, sightOf } from "../calls/sight"
import type { Stores } from "../calls/stores"
import {
  besideCopy,
  copyOf,
  groupedOf,
  identityOf,
  leads,
  sheetsOf,
  showsOf,
} from "../registry"
import {
  entries,
  find,
  focused,
  projectIn,
  samePane,
  type Workspaces,
} from "../tiling/model"
import { inCard } from "../tiling/tiles"
import {
  closing,
  groupOf,
  openingHere,
  placed,
  type Placing,
} from "../tiling/opening"
import type { useTiling } from "../tiling/useTiling"
import type { Shell } from "./actions"
import { draftAt, type FolderFirst } from "./draft-folder"
import type { useDrawer } from "./Drawer"
import type { usePeek } from "./Peek"
import type { useSheet } from "./Sheet"

/**
 * The Window's `open`: into the drawer when asked so, as the Sheet for a
 * Pane that comes so, and else in the workspaces, where the engine places
 * it.
 */
export function openerOf({
  drawer,
  sheet,
  peek: { peekNow, setPeek },
  tiling,
  stores,
  home,
  placing,
  hideList,
  folder,
}: {
  drawer: Pick<ReturnType<typeof useDrawer>, "into" | "drawn">
  sheet: Pick<ReturnType<typeof useSheet>, "show">
  peek: Pick<ReturnType<typeof usePeek>, "peekNow" | "setPeek">
  tiling: Pick<ReturnType<typeof useTiling>, "change" | "drawnNow" | "update">
  stores: Stores
  home: ProjectId
  placing: Placing
  /** Takes away the list a narrow window shows over the Panes; false
   * when it shows none. */
  hideList: () => boolean
  folder: FolderFirst
}): Shell["open"] {
  const { change, drawnNow } = tiling
  const open: Shell["open"] = (
    asked,
    project,
    { beside, again = true, update, toggle, drawer: inDrawer, ...how } = {}
  ) => {
    let pane = asked
    if (inDrawer) return drawer.into(pane, project ?? home)
    if (sheetsOf(pane)) return sheet.show(pane, project, { toggle, again })
    // The Pane that peeks, opened in the workspace, peeks no more.
    const peeked = peekNow.current
    if (
      peeked &&
      samePane({ project: project ?? peeked.project, pane }, peeked, identityOf)
    )
      setPeek(null)
    // Asked as by a key, it is to be seen (#4870), but for one opened
    // without the focus. The Sheet goes as the Pane takes the keys.
    const listed = how.via === "key" && how.focus !== false && hideList()
    // Beside a new Task in No Project, as a click in it opens one, once
    // it has the folder this Pane works in.
    const into = project ?? projectIn(drawnNow()) ?? home
    const draft = beside ? undefined : draftAt(tiling, how.from)
    const first = folder(into, asked, draft, (project, { from, focus }) => {
      const left = focus === false
      const shown = again ? {} : { again, update: left ? undefined : update }
      open(asked, project, {
        ...how,
        ...shown,
        ...(left && { focus }),
        from,
        via: "click",
      })
    })
    if (first) return
    change((w) => {
      const at = beside
        ? besideOf(w, stores.items.get(), beside, showsOf)
        : null
      const into = project ?? at?.project ?? projectIn(w) ?? home
      // Beside a Pane in a Copy of the same Project, it is in that Copy:
      // the Pane it comes from, as a click in a tile, in the drawer or an
      // Agent's Thread names it, else the one in focus, as a key's. One
      // gone since, as a tile closed, names none.
      const origin = at?.from ?? how.from
      const spot = origin === undefined ? undefined : find(w, origin)
      const near =
        origin === undefined
          ? focused(w)
          : spot
            ? w.list[spot.workspace]?.columns[spot.column]?.entries[spot.entry]
            : drawer.drawn?.id === origin
              ? drawer.drawn
              : undefined
      if (near && near.project === into)
        pane = besideCopy(asked, copyOf(near.pane))
      // Toggled, the one in focus closes when it is this one, but for one
      // the list lay over, which is only seen now.
      const entry = toggle && !listed && focused(w)
      if (entry && samePane(entry, { project: into, pane }, identityOf))
        return closing(entry.id)
      // A click in the card's Task for what may be shown already: the one
      // in this Task, as the card's + opens it, never another Task's.
      const { from, focus } = how
      if (from !== undefined && how.via === "click" && !again && !at)
        return openingHere(w, into, pane, placing, from, undefined, {
          update: update || undefined,
          focus,
        })
      // A key, or the Banda menu's line, while a Task is in the card: a
      // tab beside its Agent, as the card's + opens it, and never another
      // Task's (#3956; ADR 0134, decision 2, as of 2026-12-17). A Task
      // opens as a key opens it, and with none there it opens alone.
      const lead =
        how.via === "key" && from === undefined && !at
          ? leadOf(w, into, pane)
          : undefined
      if (lead !== undefined)
        return openingHere(w, into, pane, placing, lead, undefined, {
          update: update || undefined,
          focus,
          ...(again && { again }),
        })
      // Not again: the one shown, as its kind names it, keeps what it
      // shows, or takes these args when asked to update it. Beside its
      // Agent's Thread, where a workspace shows it, in its Group; else
      // where the engine places what is opened for an Agent.
      return placed(w, into, pane, placing, {
        ...how,
        ...(at &&
          (at.from ? { from: at.from, place: "group" } : { agents: true })),
        ...(again ? { again } : update && { update }),
      })
    })
  }
  return open
}

/** The Agent of the Group the focus is in, in `project`, that a key's
 * `pane` opens beside in the card; none for a Pane of a kind that is a
 * Group's own, as a Task, or with the focus in none. */
function leadOf(
  w: Workspaces,
  project: ProjectId,
  pane: PaneState
): string | undefined {
  const near = focused(w)
  const group = near && groupOf(w, near.id)
  if (!near || near.project !== project || !group || groupedOf(pane))
    return undefined
  return entries(w).find(
    (entry) => leads(entry) && groupOf(w, entry.id) === group
  )?.id
}

/** Where a thing is now, by the Tiles the card drew (ADR 0087). */
export function sightNow(
  thing: Parameters<WindowApi["sight"]>[0],
  state: Workspaces,
  away: ReadonlySet<string>
): ReturnType<WindowApi["sight"]> {
  if (!thing) return inFront() ? "in-window" : "away"
  return sightOf(state, thing, inFront(), showsOf, { drawn: inCard, away })
}
