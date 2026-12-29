/**
 * A border of the card the mouse drags (#2742, row 52; ADR 0188): the
 * one between the card's two sides, which sizes the Agent's column, and
 * the line between the split panel's two tiles, which sizes the upper one
 * (#4201). It keeps nothing: while it is dragged the card is drawn
 * straight, as the pointer moves, and let go it says the share it was
 * drawn at, which the card asks the engine to keep and the Tiling draws
 * at once: what the drag drew goes with the drag. It goes as far as the
 * hand and no further, between its two sides' leasts: no set width holds
 * it, and nothing is drawn over it (#5717). A double-click, or Enter,
 * gives the half back; Esc puts it back as it was; the arrows size it
 * too.
 */
import {
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
  useState,
} from "react"
import { useBorderDrag } from "@banda/ui/hooks/use-border-drag"
import { cn } from "@banda/ui/lib/utils"
import {
  AGENT_LEAST,
  type CardRoom,
  PANEL_LEAST,
  TILE_LEAST,
  within,
} from "../tiling/card"
import { free, type Width } from "../tiling/model"
import { cardRoom, tileRoom } from "../tiling/tiles"

/** The Agent's column `share` of the card wide, as the card draws it:
 * never under its own least, nor leaving the side panel under its. */
export const widthOf = (share: number) =>
  `clamp(${AGENT_LEAST}rem, ${Math.round(share * 1000) / 10}%, calc(100% - ${PANEL_LEAST}rem))`

/** The split panel's rows, its upper tile `share` of the two tiles'
 * bodies, the lower tile's tabs between them: neither body under its
 * least, while the card has room for the two. */
export const rowsOf = (share: number) => {
  const least = `min(${TILE_LEAST}rem,30%)`
  return `minmax(${least},${share}fr) auto minmax(${least},${1 - share}fr)`
}

/** What a border sizes, and how it stands. */
type Axis = {
  /** Across the card, sideways; else down it. */
  across: boolean
  label: string
  /** The drag overrides the grid track while the pointer holds it. */
  draw: (share: number) => string
  drag: string
  room: () => CardRoom | undefined
  /** Where its handle stands in the card. */
  place: string
}

const AXES = {
  agent: {
    across: true,
    label: "The Agent's width",
    draw: widthOf,
    drag: "--agent-drag",
    room: cardRoom,
    // On the panel's side of the line: the Thread's scrollbar is at the
    // other, and stays the pointer's.
    place: "inset-y-0 left-0 col-start-2 w-1.5 cursor-col-resize",
  },
  tiles: {
    across: false,
    label: "The upper tile's height",
    draw: rowsOf,
    drag: "--split-drag",
    room: tileRoom,
    // At the top of the lower tile's tabs, its grid area: it goes with
    // them as the rows change.
    place: "inset-x-0 top-0 h-1.5 -translate-y-1/2 cursor-row-resize",
  },
} satisfies Record<string, Axis>

/** A step of the keys, of the room. */
const STEP = 0.02

export function Border({
  sizes,
  card,
  share,
  onWidth,
  className,
}: {
  /** The Agent's column, or the split panel's upper tile. */
  sizes: keyof typeof AXES
  card: RefObject<HTMLDivElement | null>
  /** The share the engine keeps; none, half. */
  share: number | undefined
  /** The share to keep; none for the half. */
  onWidth: (width: Width | undefined) => void
  className?: string
}) {
  const axis: Axis = AXES[sizes]
  const [dragging, setDragging] = useState(false)
  const start = useBorderDrag()

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    const element = card.current
    const room = axis.room()
    if (!element || !room) return
    let to: number | undefined

    // A move comes once a frame, and draws the card straight: the line
    // goes as far as the pointer went, from where it was.
    const move = (by: number) => {
      to = within(room, room.share + by / room.scale)
      element.style.setProperty(axis.drag, axis.draw(to))
    }
    const finish = (keep: boolean) => {
      setDragging(false)
      // The card draws what the engine keeps, so the drag's drawing goes
      // first: a share the engine keeps already, or refuses, draws
      // nothing anew.
      element.style.removeProperty(axis.drag)
      if (keep && to !== undefined) onWidth(free(to))
    }
    if (start(event, axis.across ? "width" : "height", move, finish))
      setDragging(true)
  }

  const onKeyDown = (event: ReactKeyboardEvent) => {
    if (event.key === "Enter") {
      event.preventDefault()
      onWidth(undefined)
      return
    }
    const arrows: Record<string, number> = axis.across
      ? { ArrowLeft: -STEP, ArrowRight: STEP }
      : { ArrowUp: -STEP, ArrowDown: STEP }
    const by = arrows[event.key]
    const room = axis.room()
    if (by === undefined || !room) return
    event.preventDefault()
    onWidth(free(within(room, room.share + by)))
  }

  return (
    <div
      role="separator"
      aria-orientation={axis.across ? "vertical" : "horizontal"}
      aria-label={axis.label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={share === undefined ? undefined : Math.round(share * 100)}
      tabIndex={0}
      data-dragging={dragging ? "" : undefined}
      className={cn(
        "group/border absolute z-raised touch-none outline-none",
        axis.place,
        className
      )}
      onPointerDown={onPointerDown}
      onDoubleClick={() => onWidth(undefined)}
      onKeyDown={onKeyDown}
    >
      <span
        className={cn(
          "pointer-events-none absolute bg-foreground/30 opacity-0 transition-opacity duration-(--dur-fast) ease-(--ease) group-hover/border:opacity-100 group-focus-visible/border:opacity-100 group-data-dragging/border:opacity-100",
          axis.across ? "inset-y-0 left-0 w-px" : "inset-x-0 top-1/2 h-px"
        )}
      />
    </div>
  )
}
