/**
 * Where the Person looks, for a thing that calls (ADR 0011, decision 1;
 * ADR 0087, decision 9), from the workspaces, what of the one on screen
 * shows, and whether the window is in front. Pure, so plain tests cover
 * it: what shows, the Tiling measures.
 */
import type { ProjectId } from "@banda/contract"
import type { Columns } from "@banda/contract/look"
import type { Beside, Sight } from "@banda/ui/module"
import { type Call, type Lists, listedOf, type PaneState } from "@banda/ui/pane"
import { byOrder, placeIn } from "../sidebar"
import {
  type Column,
  current,
  find,
  focused,
  isShowing,
  showing,
  shownIn,
  type Workspaces,
} from "../tiling/model"

/** The thing a Pane shows, as the registry knows it. */
export type Shows = (pane: PaneState) => string | null

/** How much of a Tile shows inside the Strip's clip for it to be on
 * screen (ADR 0087, decision 9). */
const ON_SCREEN_SHARE = 0.5

/** What of the workspace on screen shows: the share of each column inside
 * its Strip's clip, by its id, as the Tiling measures it (`shownOf`, in
 * `tiling/layout.ts`); none when nothing is measured. */
export type Shown = () => ReadonlyMap<string, number> | undefined

/** What the screen shows of the workspace on screen, past its model. */
export type Screen = {
  /** How columns show their Panes: a Tile behind another tab does not
   * show (`look.display`). */
  look?: Pick<Columns, "display">
  /** What of the Strip shows; left out, every column shows whole. */
  shown?: Shown
  /** The Panes in windows of their own (ADR 0025, decision 9): those
   * windows show them, wherever the Strip has their stand-ins. */
  away?: ReadonlySet<string>
  /** A Pane is zoomed over the whole window (`Alt+Shift+F`): the focused
   * one, and no other shows. */
  zoomed?: boolean
  /** Whether the window draws the Tile of the entry of this id at all,
   * where it draws the workspace not by its columns, as the new window's
   * card does (ADR 0188): then that alone says what shows. */
  drawn?: (id: string) => boolean
}

/**
 * Where the Person looks for `thing`: at it, in the focused Pane of the
 * window in front; on screen, in a Tile at least half of which shows
 * inside the Strip's clip, as the Tiling measures it, so in Solo only the
 * filled Group's, which takes the whole clip; else in the window, or away.
 * `shown` is asked only for a thing a Tile of the workspace on screen
 * shows, outside a window of its own and with no Pane zoomed; with nothing
 * measured, as while the overview shows the Strip whole, every column
 * shows whole. Where the window says what it has `drawn`, a Tile it drew
 * is on screen and no other is, but one in a window of its own.
 */
export function sightOf(
  workspaces: Workspaces,
  thing: { project: ProjectId; about: string },
  front: boolean,
  shows: Shows,
  { look, shown, away, zoomed, drawn }: Screen = {}
): Sight {
  if (!front) return "away"
  const isIt = (entry: { project: ProjectId; pane: PaneState }) =>
    isShowing(entry, thing, shows)
  const entry = focused(workspaces)
  if (entry && isIt(entry)) return "looking"
  const tiles = current(workspaces).columns.flatMap((column) =>
    (drawn ? column.entries : shownIn(column, look))
      .filter(isIt)
      .filter(({ id }) => !drawn || away?.has(id) || drawn(id))
      .map((entry) => ({ column, entry }))
  )
  if (tiles.length === 0) return "in-window"
  if (tiles.some(({ entry }) => away?.has(entry.id))) return "on-screen"
  if (zoomed) return "in-window"
  const shares = shown?.()
  const enough = ({ column }: { column: Column }) =>
    (shares?.get(column.id) ?? 1) >= ON_SCREEN_SHARE
  return tiles.some(enough) ? "on-screen" : "in-window"
}

/**
 * Where the thing `agent` works in is, for `WindowApi.beside`: its Project,
 * from what the modules list; the entry that shows it, on any workspace;
 * and the Panes of the columns left and right of that entry's, none
 * where no workspace shows it. None when nothing listed is that Agent's.
 */
export function besideOf(
  workspaces: Workspaces,
  lists: Lists,
  agent: string,
  shows: Shows
): (Beside & { from?: string }) | null {
  const thing = listedOf(lists, agent)
  if (!thing) return null
  const { project } = thing
  const entry = showing(workspaces, { project, about: thing.listed.id }, shows)
  const at = entry && find(workspaces, entry.id)
  if (!entry || !at) return { project, left: null, right: null }
  const { columns } = workspaces.list[at.workspace]
  const panes = (column: number) =>
    columns[column]?.entries.map((each) => each.pane) ?? []
  return {
    project,
    from: entry.id,
    left: panes(at.column - 1),
    right: panes(at.column + 1),
  }
}

/**
 * The call `Alt+U` goes to (ADR 0079, decision 4): the first below the
 * Thread at `here`, in the sidebar's `order` of `project:thing` keys, and
 * from the end back to the top. It has no order of its own, the loudest
 * first or the like: a call the sidebar lists nowhere comes last, the one
 * that called first first.
 */
export function nextCall(
  calling: readonly Call[],
  order: readonly string[],
  here?: string
): Call | undefined {
  const sorted = byOrder(
    calling,
    order,
    (call) => call.key,
    (a, b) => a.since - b.since
  )
  // From one that calls itself, the one after it: so each of those the
  // sidebar lists nowhere, as two terminals, is reached in its turn.
  const own = sorted.findIndex((call) => call.key === here)
  if (own >= 0)
    return sorted.length > 1 ? sorted[(own + 1) % sorted.length] : undefined
  const at = placeIn(order)
  const from = here === undefined ? -1 : at(here)
  return sorted.find((call) => at(call.key) > from) ?? sorted[0]
}

/** `nextCall` below the Thread the Pane `here` shows, by its key in the
 * sidebar's order, `project:thing`; from the top for a Pane of none. */
export const callAfter = (
  calling: readonly Call[],
  order: readonly string[],
  here: { project: ProjectId; subject?: string | undefined } | null
): Call | undefined =>
  nextCall(
    calling,
    order,
    here?.subject ? `${here.project}:${here.subject}` : undefined
  )
