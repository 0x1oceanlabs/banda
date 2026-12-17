/**
 * What the Window's `open` does with a Pane, and what it sees of a thing
 * (`sight`): asked by an action, a module, a tile or the Person.
 */
import { inFront } from "@banda/ui/hooks/use-in-front"
import type { WindowApi } from "@banda/ui/module"
import type { ProjectId } from "@banda/contract"
import { besideOf, sightOf } from "../calls/sight"
import type { Stores } from "../calls/stores"
import { columnsOf } from "../look"
import { besideCopy, copyOf, identityOf, sheetsOf, showsOf } from "../registry"
import { shownOf } from "../tiling/layout"
import {
  current,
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
  change,
  stores,
  home,
  placing,
  card,
}: {
  drawer: Pick<ReturnType<typeof useDrawer>, "into" | "drawn">
  sheet: Pick<ReturnType<typeof useSheet>, "show">
  peek: Pick<ReturnType<typeof usePeek>, "peekNow" | "setPeek">
  change: ReturnType<typeof useTiling>["change"]
  stores: Stores
  home: ProjectId
  placing: Placing
  /** Whether the new window's card shows, which keeps the Person in its
   * Task. */
  card: () => boolean
}): Shell["open"] {
  return (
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
      // Toggled, the one in focus closes when it is this one.
      const entry = toggle && focused(w)
      if (entry && samePane(entry, { project: into, pane }, identityOf))
        return closing(entry.id)
      // A click in the card's Task for what may be shown already: the one
      // in this Task, as the card's + opens it, never another Task's.
      const { from, focus } = how
      if (from !== undefined && how.via === "click" && !again && !at && card())
        return openingHere(w, into, pane, placing, from, undefined, {
          update: update || undefined,
          focus,
        })
      // A key, or the Banda menu's line, while a Task is in the card: a
      // tab beside its Agent, as the card's + opens it, and never another
      // Task's (#3956; ADR 0134, decision 2, as of 2026-12-17). With none
      // there it opens alone, as below.
      const task = from === undefined && !at && card() ? focused(w) : null
      if (task && task.project === into && groupOf(w, task.id) !== undefined)
        return openingHere(w, into, pane, placing, task.id, undefined, {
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
}

/**
 * Where a thing is to the Person now (`WindowApi.sight`): what shows is
 * measured as it is asked, only for a Tile on the workspace on screen
 * (ADR 0087, decision 9). `zoomed`: under a zoom no other Tile shows.
 * In the new window's `card` (ADR 0188) what shows is what the card
 * drew, each Tile not hidden (`inCard`): no column's share is measured,
 * and a zoom left from the old window hides nothing.
 */
export function sightNow(
  thing: Parameters<WindowApi["sight"]>[0],
  state: Workspaces,
  away: ReadonlySet<string>,
  zoomed: boolean,
  card = false
): ReturnType<WindowApi["sight"]> {
  if (!thing) return inFront() ? "in-window" : "away"
  if (card)
    return sightOf(state, thing, inFront(), showsOf, { drawn: inCard, away })
  const look = columnsOf()
  return sightOf(state, thing, inFront(), showsOf, {
    look,
    shown: () => shownOf(current(state), look),
    away,
    zoomed,
  })
}
