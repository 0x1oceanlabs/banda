/**
 * What a framed Pane asks of the workspaces (`Frame`), as the Window
 * answers it: the Tiling's changes, the Window's actions, the Pane's own
 * window, and where a Pane stands for its menu (ADR 0066).
 */
import { type RefObject, useMemo } from "react"
import { listedIn, type Stores } from "../calls/stores"
import { columnsOf } from "../look"
import { sheetsOf, showsOf } from "../registry"
import { targetsOf } from "../tiling/actions"
import { floorsOf } from "../tiling/layout"
import {
  displayOf,
  find,
  focusEntry,
  heightsOf,
  share,
  widthIn,
  type Workspaces,
} from "../tiling/model"
import { inSight } from "../tiling/beside"
import {
  apart,
  apartThere,
  closing,
  openingFrom,
  openingHere,
} from "../tiling/opening"
import { cardSides } from "../tiling/tiles"
import type { Frame } from "../tiling/PaneFrame"
import type { useTiling } from "../tiling/useTiling"
import type { Shell } from "./actions"
import { standRowsOf } from "./items"
import { useOwnWindow } from "./here"

/** The Window's `Frame`, the same while what it is made of is. */
export function useFrame({
  tiling: { change, update, name, drawnNow },
  parts,
  stores,
  popOut,
  away,
}: {
  tiling: Pick<
    ReturnType<typeof useTiling>,
    "change" | "update" | "name" | "drawnNow"
  >
  parts: Shell
  stores: Stores
  popOut: (entry: string) => void
  /** The Panes in windows of their own, as they are now. */
  away: RefObject<ReadonlySet<string>>
}): Frame {
  const own = useOwnWindow()
  return useMemo(
    () => ({
      // A tile takes the focus as the DOM gives it, where it is in sight;
      // by its turn, the Person may have gone to another workspace.
      focus: (entry) =>
        change((w) => (inSight(w, entry) ? focusEntry(w, entry) : undefined)),
      // A Pane that comes as the Sheet comes so, asked for from a tile too.
      open: (project, pane, from, place) => {
        if (place === "apart") {
          if (!parts.here.get().next)
            return change((w) => apartThere(w, project, pane, from))
          // Asked until it stands: opened or gone over, given its line,
          // then brought to the front. What drew nothing, as one refused,
          // is not asked again.
          let was: Workspaces | undefined
          const step = (w: Workspaces) => {
            if (w === was) return undefined
            was = w
            return apart(w, project, pane, from, cardSides())
          }
          void change(step)
          void change(step)
          return change(step)
        }
        if (sheetsOf(pane)) return parts.open(pane, project)
        return change((w) =>
          // The new window's card keeps the Person in its Task.
          (parts.here.get().next ? openingHere : openingFrom)(
            w,
            project,
            pane,
            parts.placing(),
            from,
            place
          )
        )
      },
      update,
      name,
      close: (entry) => change(() => closing(entry)),
      run: parts.run,
      arrange: (plan) => change(() => plan),
      // A phone has no window of a Pane's own: its menu offers none.
      ...(own && { popOut, own }),
      // As the window draws it now, when the menu opens.
      stand: (entry) => {
        const state = drawnNow()
        const spot = find(state, entry)
        if (!spot) return undefined
        const workspace = state.list[spot.workspace]
        const column = workspace?.columns[spot.column]
        if (!workspace || !column) return undefined
        const look = columnsOf()
        const floor = floorsOf(workspace.id, look)
        const shown = column.entries[spot.entry]
        const listed = shown && listedIn(stores.items.get(), shown, showsOf)
        return {
          width: share(widthIn(workspace, column, look, floor)) ?? 0.5,
          // A side whole in the new window's card, which this device's
          // view keeps (#3254): there `column.maximize` changes that.
          full: (parts.here.get().next ? column.whole : column.full) === true,
          deck: displayOf(column, look) === "deck",
          panes: column.entries.length,
          height: heightsOf(column)[spot.entry] ?? 1,
          left: spot.column > 0,
          right: spot.column < workspace.columns.length - 1,
          workspace: spot.workspace + 1,
          targets: targetsOf(state, spot, parts.projectOf),
          away: away.current.has(entry),
          presets: look.presets,
          heights: look.heights,
          floor: floor?.(column) ?? 0,
          // What its Item's item actions offer here (ADR 0087, decision 12).
          items: listed
            ? standRowsOf(listed, shown.project, parts.projects(), "pane")
            : [],
          beside: listed
            ? standRowsOf(listed, shown.project, parts.projects(), "beside")
            : [],
        }
      },
    }),
    [change, update, name, parts, popOut, own, stores, drawnNow, away]
  )
}
