/**
 * A border of the card the mouse drags (#2742, row 52; ADR 0188): the
 * one between the card's two sides, which sizes the Agent's column, and
 * the line between the split panel's two tiles, which sizes the upper one
 * (#4201). It keeps nothing: while it is dragged the card is drawn
 * straight, as the pointer moves, and let go it says the share it was
 * drawn at, which the card asks the engine to keep and the Tiling draws
 * at once: what the drag drew goes with the drag. Near one of the look's
 * set shares it holds there (row 53): they show on the card's edge while
 * it is dragged, and for a moment as a key steps it. A double-click, or
 * Enter, gives the look's own back; Esc puts it back as it was; the
 * arrows size it too.
 */
import {
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from "react"
import type { Columns } from "@banda/contract/look"
import { type Marks, WidthMarks } from "@banda/ui/components/width-marks"
import { THRESHOLD } from "@banda/ui/lib/borders"
import { cn } from "@banda/ui/lib/utils"
import { columnsOf } from "../look"
import { type CardRoom, pulledBy, setWidths, TILE_LEAST } from "../tiling/card"
import { free, share as shareOf, type Width } from "../tiling/model"
import { cardRoom, tileRoom } from "../tiling/tiles"

/** The custom property the card's first column is as wide as. */
export const AGENT_WIDTH = "--agent-width"
/** The one the split panel's rows are, under the card's head. */
export const SPLIT_ROWS = "--split-rows"

/** The Agent's column `share` of the card wide, as the card draws it:
 * never under its own least, nor leaving the side panel under its. */
export const widthOf = (share: number, least: number, beside: number) =>
  `clamp(${least}rem, ${Math.round(share * 1000) / 10}%, calc(100% - ${beside}rem))`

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
  /** The custom property the card draws it by, and the one a drag draws
   * it with, over that one, while it lasts: the card's own drawing is
   * never written over. */
  own: string
  drag: string
  room: () => CardRoom | undefined
  steps: (look: Columns) => readonly Width[]
  /** Where its handle stands in the card. */
  place: string
  /** Where it stands as the card draws it, for its tag; else where its
   * share is in its room. */
  stands?: string
}

const AXES = {
  agent: {
    across: true,
    label: "The Agent's width",
    own: AGENT_WIDTH,
    drag: "--agent-drag",
    room: cardRoom,
    steps: (look) => look.presets,
    stands: "var(--agent-drag, var(--agent-width))",
    // On the panel's side of the line: the Thread's scrollbar is at the
    // other, and stays the pointer's.
    place:
      "inset-y-0 left-[var(--agent-drag,var(--agent-width))] w-1.5 cursor-col-resize",
  },
  tiles: {
    across: false,
    label: "The upper tile's height",
    own: SPLIT_ROWS,
    drag: "--split-drag",
    room: tileRoom,
    steps: (look) => look.heights,
    // At the top of the lower tile's tabs, its grid area: it goes with
    // them as the rows change.
    place: "inset-x-0 top-0 h-1.5 -translate-y-1/2 cursor-row-resize",
  },
} satisfies Record<string, Axis>

/** A step of the keys, of the room. */
const STEP = 0.02

/** How long the set shares show once a key sized it, in ms. */
const FLASH = 900

/** Where `share` of the `room` stands from the card's edge. */
const at = (room: CardRoom, share: number) =>
  `${(room.start ?? 0) + share * room.scale}px`

/** The border at `width` as its marks say it: the set shares the `room`
 * has, the one it is at, and its name, else its share. */
function marksOf(
  axis: Axis,
  width: Width,
  room: CardRoom | undefined
): Marks | undefined {
  const now = shareOf(width)
  if (!room || now === undefined) return undefined
  const dots = setWidths(room, axis.steps(columnsOf())).map((step) => {
    const stands = shareOf(step) ?? 0
    // A share is kept to three places (`free`).
    const held = step === width || free(stands) === free(now)
    return { step, held, at: at(room, stands) }
  })
  return {
    dots,
    at: axis.stands ?? at(room, now),
    says: dots.find((dot) => dot.held)?.step ?? `${Math.round(now * 100)}%`,
  }
}

export function Border({
  sizes,
  card,
  share,
  draw,
  onWidth,
  className,
}: {
  /** The Agent's column, or the split panel's upper tile. */
  sizes: keyof typeof AXES
  card: RefObject<HTMLDivElement | null>
  /** The share the engine keeps; none, the look's own. */
  share: number | undefined
  /** A share as the card draws it (`widthOf`, `rowsOf`). */
  draw: (share: number) => string
  /** The share to keep; none for the look's own. */
  onWidth: (width: Width | undefined) => void
  className?: string
}) {
  const axis: Axis = AXES[sizes]
  const [dragging, setDragging] = useState(false)
  // What the set shares say while it is dragged, and a key's moment.
  const [marks, setMarks] = useState<Marks>()
  const [flash, setFlash] = useState<Marks>()
  // A share the engine keeps that no drag here gave came by a key, or
  // from another window: the set shares show for a moment.
  const was = useRef(share)
  const dragged = useRef<number>(undefined)
  useEffect(() => {
    if (was.current === share) return
    was.current = share
    const own = dragged.current === share
    dragged.current = undefined
    if (own || share === undefined) return setFlash(undefined)
    setFlash(marksOf(axis, free(share), axis.room()))
    const timer = setTimeout(() => setFlash(undefined), FLASH)
    return () => clearTimeout(timer)
  }, [share, axis])
  // A drag ends with the border: one side whole, or a window grown
  // narrow, takes the border away under the pointer.
  const stop = useRef<() => void>(undefined)
  useEffect(() => () => stop.current?.(), [])

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    const element = card.current
    const room = axis.room()
    if (event.button !== 0 || !element || !room) return
    event.preventDefault()
    const handle = event.currentTarget
    handle.setPointerCapture(event.pointerId)
    const root = document.documentElement
    root.dataset.drag = axis.across ? "width" : "height"
    const from = axis.across ? event.clientX : event.clientY
    const look = columnsOf()
    const steps = axis.steps(look)
    let width: Width | undefined

    // A move comes once a frame, and draws the card straight: the line
    // goes as far as the pointer went, from where it was.
    // A click's shake moves nothing: the magnet would take it far.
    const move = (to: PointerEvent) => {
      const by = (axis.across ? to.clientX : to.clientY) - from
      if (width === undefined && Math.abs(by) < THRESHOLD) return
      width = pulledBy(room, by, steps, look.snap)
      element.style.setProperty(axis.drag, draw(shareOf(width) ?? room.share))
      setMarks(marksOf(axis, width, room))
    }
    const finish = (keep: boolean) => {
      stop.current = undefined
      handle.removeEventListener("pointermove", move)
      handle.removeEventListener("pointerup", up)
      handle.removeEventListener("lostpointercapture", lost)
      window.removeEventListener("keydown", onKey, true)
      delete root.dataset.drag
      setDragging(false)
      setMarks(undefined)
      // The card draws what the engine keeps, so the drag's drawing goes
      // first: a share the engine keeps already, or refuses, draws
      // nothing anew.
      element.style.removeProperty(axis.drag)
      if (!keep || width === undefined) return
      const kept = shareOf(width)
      if (kept !== share) dragged.current = kept
      onWidth(width)
    }
    const up = () => finish(true)
    const lost = () => finish(false)
    const onKey = (key: KeyboardEvent) => {
      if (key.key !== "Escape") return
      key.preventDefault()
      key.stopPropagation()
      finish(false)
    }
    handle.addEventListener("pointermove", move)
    handle.addEventListener("pointerup", up)
    handle.addEventListener("lostpointercapture", lost)
    window.addEventListener("keydown", onKey, true)
    stop.current = () => finish(false)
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
    const to = Math.max(room.least, Math.min(room.most, room.share + by))
    onWidth(free(to))
  }

  return (
    <>
      <div
        role="separator"
        aria-orientation={axis.across ? "vertical" : "horizontal"}
        aria-label={axis.label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={
          share === undefined ? undefined : Math.round(share * 100)
        }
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
      <WidthMarks now={marks ?? flash} down={!axis.across} />
    </>
  )
}
