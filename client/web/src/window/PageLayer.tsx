import { PANE_LAYER } from "@banda/ui/pane"
import { useModHeld } from "../tiling/held"

/**
 * The page's one layer where Panes keep what they draw wherever they
 * move, as browser pages (ADR 0013, decision 1; `pages.ts`). The root of
 * each page of the window draws it once, after the Panes and before what
 * lies over them, and never moves it: Electron destroys a `<webview>`
 * that moves, so the old window and the new one share it, and a switch
 * between them keeps every page (#4402). It clips and contains what it
 * holds, as the workspaces did: a page beside the screen widens nothing
 * that scrolls, and a page that follows its slot lays out and paints
 * nothing outside it (ADR 0088, decision 8). While the mod is held its
 * pages let the mouse through where the window carries Panes, as Shell's
 * do and a window of one Pane's does not (`held.ts`, #4415).
 */
export function PageLayer({ carries = false }: { carries?: boolean }) {
  useModHeld(carries)
  return (
    <div
      {...{ [PANE_LAYER]: "" }}
      className="pointer-events-none absolute inset-0 overflow-clip [contain:strict]"
    />
  )
}
