/**
 * What a framed Pane asks of the workspaces (`Frame`), as the Window
 * answers it: the Tiling's changes, the Window's actions, the Pane's own
 * window, and where a Pane stands for its menu (ADR 0066).
 */
import type { ProjectId } from "@banda/contract"
import type { PaneState } from "@banda/ui/pane"
import { type RefObject, useMemo } from "react"
import { listedIn, type Stores } from "../calls/stores"
import { sheetsOf, showsOf } from "../registry"
import { find, focusEntry, type Workspaces } from "../tiling/model"
import { inSight } from "../tiling/beside"
import { apart, closing, openingHere } from "../tiling/opening"
import { cardSides } from "../tiling/tiles"
import type { Frame, OpenPlace } from "../tiling/PaneFrame"
import type { useTiling } from "../tiling/useTiling"
import type { Shell } from "./actions"
import { draftAt, type FolderFirst, type Where } from "./draft-folder"
import { standRowsOf } from "./items"
import { useOwnWindow } from "./here"

/** The Window's `Frame`, the same while what it is made of is. */
export function useFrame({
  tiling: { change, update, name, drawnNow },
  parts,
  stores,
  popOut,
  away,
  folder,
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
  folder: FolderFirst
}): Frame {
  const own = useOwnWindow()
  return useMemo(() => {
    const open = (
      project: ProjectId,
      pane: PaneState,
      { from, focus }: Where,
      place?: OpenPlace
    ) => {
      if (place === "apart") {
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
      // A Pane that comes as the Sheet comes so, asked for from a tile too.
      if (sheetsOf(pane)) return parts.open(pane, project)
      return change((w) =>
        // The new window's card keeps the Person in its Task.
        openingHere(w, project, pane, parts.placing(), from, place, {
          update: focus === false ? undefined : true,
          focus,
        })
      )
    }
    return {
      // A tile takes the focus as the DOM gives it, where it is in sight;
      // by its turn, the Person may have gone to another workspace.
      focus: (entry) =>
        change((w) => (inSight(w, entry) ? focusEntry(w, entry) : undefined)),
      open: (project, pane, from, place) => {
        const draft = draftAt({ drawnNow, update }, from)
        const first = folder(project, pane, draft, (into, at) => {
          void open(into, pane, at, at.sent ? undefined : place)
        })
        return first ?? open(project, pane, { from }, place)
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
        const shown = column.entries[spot.entry]
        const listed = shown && listedIn(stores.items.get(), shown, showsOf)
        return {
          away: away.current.has(entry),
          // What its Item's item actions offer here (ADR 0087, decision 12).
          items: listed
            ? standRowsOf(listed, shown.project, parts.projects(), "pane")
            : [],
          beside: listed
            ? standRowsOf(listed, shown.project, parts.projects(), "beside")
            : [],
        }
      },
    }
  }, [change, update, name, parts, popOut, own, stores, drawnNow, away, folder])
}
