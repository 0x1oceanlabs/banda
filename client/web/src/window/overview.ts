/**
 * Whether the overview covers the workspaces (ADR 0025): open, closed, or
 * closing, while it moves away and is drawn still.
 */
import { useCallback, useMemo, useState } from "react"

/** The overview's state and its doors, as the window keeps them. */
export type OverviewShown = ReturnType<typeof useOverviewShown>

export function useOverviewShown() {
  const [overviewState, setOverview] = useState<"closed" | "open" | "closing">(
    "closed"
  )
  const toggleOverview = useCallback(
    () => setOverview((was) => (was === "open" ? "closing" : "open")),
    []
  )
  const closeOverview = useCallback(() => setOverview("closing"), [])
  // Its move away over, it is drawn no more.
  const leftOverview = useCallback(
    () => setOverview((was) => (was === "closing" ? "closed" : was)),
    []
  )
  // The same while its state is, so a card it is handed to draws again
  // only as the overview opens or closes.
  return useMemo(
    () => ({
      overviewState,
      /** Drawn: open, or on its way out. */
      overview: overviewState !== "closed",
      toggleOverview,
      closeOverview,
      leftOverview,
    }),
    [overviewState, toggleOverview, closeOverview, leftOverview]
  )
}
