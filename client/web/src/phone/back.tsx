/**
 * The way back, in the header of the one Pane a phone shows (SE6), or a
 * new window too narrow for the list beside it (`useSingle`): from
 * a Thread to the list; from a Pane that stands with no Thread, to what
 * was there before it, by closing it. In a narrow card the row of tabs is
 * the one head, and has the way to the list (#5716). A phone has no key and no bar
 * for either. Beside the way to the list, how many call the Person there,
 * as the list's Your turn counts them: the Bar's counts, where there is
 * no Bar.
 */
import { useRun } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import type { PaneState } from "@banda/ui/pane"
import type { Filler, HeaderProps } from "@banda/ui/slots"
import { ChevronLeftIcon } from "lucide-react"
import { groupedOf } from "../registry"
import { useCalls, useSingle } from "./Form"

function Back({ at, pane }: HeaderProps) {
  return at === "start" ? <WayBack pane={pane} /> : null
}

/** The button itself, for `pane`: in its header, or first in the row of
 * tabs that is a narrow card's one head (#5716). None in a window that
 * shows the list too. */
export function WayBack({ pane }: { pane: PaneState }) {
  const run = useRun()
  const single = useSingle()
  const calls = useCalls()
  if (!single) return null
  // A Pane that is a Group of its own, as a Thread: what opens from it
  // joins its Group, and goes back to it.
  const toList = groupedOf(pane)
  return (
    <Button
      variant="ghost"
      size="sm"
      data-phone-back=""
      aria-label={
        !toList
          ? "Back"
          : calls > 0
            ? `Back to the list: ${calls} call you`
            : "Back to the list"
      }
      // Where that row is the card's head, a Pane under it has no second
      // one: the Task's tab goes to the Task, and × closes the Pane. Its sign
      // stands 32 from the window's edge in the card's head and 16 in its row
      // of tabs, where the mock has it.
      className="-ml-1.5 shrink-0 justify-start px-1.5 tabular-nums in-data-tab-row:ml-0 in-data-[form=lead]:-ml-2 in-data-one-head:in-data-[form=tab]:hidden"
      onClick={() => run(toList ? "sidebar.show" : "pane.close")}
    >
      <ChevronLeftIcon className="size-4" />
      {toList && calls > 0 && calls}
    </Button>
  )
}

export const backHeader: Filler<"pane.header"> = {
  id: "window.back",
  slot: "pane.header",
  Fill: Back,
}
