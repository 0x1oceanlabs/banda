/**
 * The border between the card's two sides, which the mouse drags to
 * size the Agent's column (#2742, row 52; ADR 0188). It keeps nothing:
 * while it is dragged the card is drawn straight, as the pointer moves,
 * and let go it says the share the column was drawn at, which the card
 * asks the engine to keep and the Tiling draws at once: what the drag
 * drew goes with the drag. Near one of the look's set widths it holds
 * there (row 53): they show on the card's top edge while it is dragged,
 * and for a moment as a key steps the column. A double-click, or Enter,
 * gives the look's width back; Esc puts it back as it was; ← and → size
 * it too.
 */
import {
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from "react"
import { columnsOf } from "../look"
import type { CardRoom } from "../tiling/card"
import { free, share as shareOf, type Width } from "../tiling/model"
import { fitting, magnetOf, THRESHOLD, widthFor } from "../tiling/sizing"
import { cardRoom } from "../tiling/tiles"
import { type Marks, WidthMarks } from "../tiling/WidthMarks"

/** The custom property the card's first column is as wide as. */
export const AGENT_WIDTH = "--agent-width"
/** And the one a drag draws it with, over that one, while it lasts: the
 * card's own drawing is never written over. */
const AGENT_DRAG = "--agent-drag"
/** Where the border stands, dragged or not. */
const STANDS = `var(${AGENT_DRAG}, var(${AGENT_WIDTH}))`

/** The Agent's column `share` of the card wide, as the card draws it:
 * never under its own least, nor leaving the side panel under its. */
export const widthOf = (share: number, least: number, beside: number) =>
  `clamp(${least}rem, ${Math.round(share * 1000) / 10}%, calc(100% - ${beside}rem))`

/** A step of the keys, of the card's width. */
const STEP = 0.02

/** How long the set widths show once a key sized the column, in ms. */
const FLASH = 900

/** The column's `width` as its marks say it: the set widths the card has
 * `room` for, the one it is at, and its name, else its share. */
function marksOf(width: Width, room?: CardRoom): Marks | undefined {
  const at = shareOf(width)
  if (!room || at === undefined) return undefined
  const dots = fitting(columnsOf().presets, room.least, room.most).map(
    (step) => {
      const stands = shareOf(step) ?? 0
      // A share is kept to three places (`free`).
      const held = step === width || free(stands) === free(at)
      return { step, held, at: `${stands * 100}%` }
    }
  )
  return {
    dots,
    at: STANDS,
    says: dots.find((dot) => dot.held)?.step ?? `${Math.round(at * 100)}%`,
  }
}

export function Border({
  card,
  share,
  draw,
  onWidth,
}: {
  card: RefObject<HTMLDivElement | null>
  /** The share the engine keeps for the column; none, the look's own. */
  share: number | undefined
  /** A share as the card draws it (`widthOf`, with its leasts). */
  draw: (share: number) => string
  /** The width to keep; none for the look's own. */
  onWidth: (width: Width | undefined) => void
}) {
  const [dragging, setDragging] = useState(false)
  // What the set widths say while it is dragged, and a key's moment.
  const [marks, setMarks] = useState<Marks>()
  const [flash, setFlash] = useState<Marks>()
  // A width the engine keeps that no drag here gave came by a key, or
  // from another window: the set widths show for a moment.
  const was = useRef(share)
  const dragged = useRef<number>(undefined)
  useEffect(() => {
    if (was.current === share) return
    was.current = share
    const own = dragged.current === share
    dragged.current = undefined
    if (own || share === undefined) return setFlash(undefined)
    setFlash(marksOf(free(share), cardRoom()))
    const timer = setTimeout(() => setFlash(undefined), FLASH)
    return () => clearTimeout(timer)
  }, [share])
  // A drag ends with the border: one side whole, or a window grown
  // narrow, takes the border away under the pointer.
  const stop = useRef<() => void>(undefined)
  useEffect(() => () => stop.current?.(), [])

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    const element = card.current
    const room = cardRoom()
    if (event.button !== 0 || !element || !room) return
    event.preventDefault()
    const handle = event.currentTarget
    handle.setPointerCapture(event.pointerId)
    const root = document.documentElement
    root.dataset.drag = "width"
    const x0 = event.clientX
    const { presets: steps, snap } = columnsOf()
    const { share: from, least, most, scale } = room
    const held = { steps, snap: magnetOf(snap), scale }
    let width: Width | undefined

    // A move comes once a frame, and draws the card straight: the line
    // goes as far as the pointer went, from where it was.
    // A click's shake moves nothing: the magnet would take it far.
    const move = (to: PointerEvent) => {
      const by = to.clientX - x0
      if (width === undefined && Math.abs(by) < THRESHOLD) return
      const at = from + by / scale
      width = widthFor(at, held, least, most)
      element.style.setProperty(AGENT_DRAG, draw(shareOf(width) ?? at))
      setMarks(marksOf(width, room))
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
      element.style.removeProperty(AGENT_DRAG)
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
    const by = { ArrowLeft: -STEP, ArrowRight: STEP }[event.key]
    const room = cardRoom()
    if (by === undefined || !room) return
    event.preventDefault()
    const at = Math.max(room.least, Math.min(room.most, room.share + by))
    onWidth(free(at))
  }

  return (
    <>
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label="The Agent's width"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={
          share === undefined ? undefined : Math.round(share * 100)
        }
        tabIndex={0}
        data-dragging={dragging ? "" : undefined}
        // On the panel's side of the line: the Thread's scrollbar is at
        // the other, and stays the pointer's.
        className="group/border absolute inset-y-0 left-[var(--agent-drag,var(--agent-width))] z-raised w-1.5 cursor-col-resize touch-none outline-none"
        onPointerDown={onPointerDown}
        onDoubleClick={() => onWidth(undefined)}
        onKeyDown={onKeyDown}
      >
        <span className="pointer-events-none absolute inset-y-0 left-0 w-px bg-foreground/30 opacity-0 transition-opacity duration-(--dur-fast) ease-(--ease) group-hover/border:opacity-100 group-focus-visible/border:opacity-100 group-data-dragging/border:opacity-100" />
      </div>
      <WidthMarks now={marks ?? flash} />
    </>
  )
}
