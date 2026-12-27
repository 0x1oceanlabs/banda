/** How a line opens to what it folds. */
import { useEffect, useRef, useState } from "react"
import { growIntoView } from "../entries/parts/into-view"

/** Whether a line is open, for its row's `ref` and its `WorkFold`. Find
 * reveals a match (`found`) without changing what the Person opened. What a
 * `quiet` line opens to would be out of sight at the chat's end: it comes
 * into view. */
export function useOpens(found: boolean, quiet: boolean) {
  const [open, onOpenChange] = useState(false)
  const row = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (open && quiet && row.current) return growIntoView(row.current)
  }, [open, quiet])
  return [row, { open: open || found, onOpenChange }] as const
}
