/**
 * The side panel's buttons, in the card's head (#2742, row 38; ADR
 * 0188): ⤢ gives the panel the whole card and back, ◨ hides the panel
 * and shows it; + is the card's parts' (`card/Opens.tsx`). They keep
 * nothing: a side whole is what this device looks at (`View.whole`, read
 * by `cardOf`). A click leaves the focus in the tile, as a tab's does.
 * On, one is a brighter sign with no chip (#5716).
 */
import { Button } from "@banda/ui/components/button"
import { HEAD_ON } from "@banda/ui/components/pane-header"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { cn } from "@banda/ui/lib/utils"
import {
  ExpandIcon,
  Maximize2Icon,
  Minimize2Icon,
  PanelRightIcon,
  ShrinkIcon,
  SquareArrowOutUpRightIcon,
} from "lucide-react"
import { type ReactNode, useMemo } from "react"
import { type Frame, menuOf } from "../tiling/PaneFrame"

/** A button of the two that act on the panel as it stands: pressed or
 * not, named by what a click does, and taking no focus from the tile. */
function Tool({
  says,
  pressed,
  className,
  onClick,
  children,
}: {
  says: string
  pressed: boolean
  className?: string
  onClick: () => void
  children: ReactNode
}) {
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      aria-label={says}
      aria-pressed={pressed}
      title={says}
      className={cn("shrink-0 text-muted-foreground", HEAD_ON, className)}
      onMouseDown={(event) => event.preventDefault()}
      onClick={onClick}
    >
      {children}
    </Button>
  )
}

/** ⤢: the side panel over the whole card, and back beside the Agent. */
export function Whole({ on, onClick }: { on: boolean; onClick: () => void }) {
  return (
    <Tool
      says={on ? "Back beside the Agent" : "The side panel over the card"}
      pressed={on}
      onClick={onClick}
    >
      {on ? <Minimize2Icon /> : <Maximize2Icon />}
    </Tool>
  )
}

/** ◨: hides the side panel, and shows it. Hidden, a dot says it holds
 * Panes, in the call's colour while one an Agent opened was not seen. */
export function Side({
  hidden,
  marked = false,
  onClick,
}: {
  hidden: boolean
  marked?: boolean
  onClick: () => void
}) {
  return (
    <Tool
      says={hidden ? "Show the side panel" : "Hide the side panel"}
      pressed={!hidden}
      className="relative"
      onClick={onClick}
    >
      <PanelRightIcon />
      {hidden && (
        <span
          data-marked={marked || undefined}
          className="absolute top-0.5 right-0.5 size-1.5 rounded-full bg-muted-foreground data-marked:bg-attention"
        />
      )}
    </Tool>
  )
}

/**
 * The Pane's own two doors in its header, in the new window (rows 97 and
 * 98): over the whole window, the sidebar and the card, and back
 * (`pane.zoom`, the window's zoom); in a window of its own and back
 * (`pane.pop-out`). Each runs its key's action on the Pane, given the
 * focus first (`menuOf`). A Pane away has none: its place in the card
 * says so and offers the way back.
 */
export function Doors({
  entry,
  zoomed,
  frame,
}: {
  entry: string
  zoomed: boolean
  frame: Frame
}) {
  const keyOf = useKeyLabel()
  // A phone has no window of a Pane's own, a browser's is a tab (#4610).
  const { run, popOut } = useMemo(() => menuOf(frame, entry), [frame, entry])
  return (
    <>
      <Tool
        says={keyOf(
          "pane.zoom",
          zoomed ? "Back in the card" : "Over the whole window"
        )}
        pressed={zoomed}
        onClick={() => run("pane.zoom")}
      >
        {zoomed ? <ShrinkIcon /> : <ExpandIcon />}
      </Tool>
      {popOut && (
        <Tool
          says={`In a ${popOut} of its own`}
          pressed={false}
          onClick={() => run("pane.pop-out")}
        >
          <SquareArrowOutUpRightIcon />
        </Tool>
      )}
    </>
  )
}
