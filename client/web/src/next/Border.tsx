/**
 * The border between the card's two sides, which the mouse drags to
 * size the Agent's column (#2742, row 52; ADR 0188). It keeps nothing:
 * while it is dragged the card is drawn straight, as the pointer moves,
 * and let go it says the share the column was drawn at, which the card
 * asks the engine to keep and the Tiling draws at once: what the drag
 * drew goes with the drag. A double-click, or Enter, gives the look's
 * width back; Esc puts it back as it was; ← and → size it too.
 */
import {
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from "react"

/** The custom property the card's first column is as wide as. */
export const AGENT_WIDTH = "--agent-width"

/** The Agent's column `share` of the card wide, as the card draws it:
 * never under its own least, nor leaving the side panel under its. */
export const widthOf = (share: number, least: number, beside: number) =>
  `clamp(${least}rem, ${Math.round(share * 1000) / 10}%, calc(100% - ${beside}rem))`

/** A step of the keys, of the card's width. */
const STEP = 0.02
const within = (share: number) => Math.min(1, Math.max(0, share))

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
  /** The share to keep; none for the look's own. */
  onWidth: (share: number | undefined) => void
}) {
  const [dragging, setDragging] = useState(false)
  // A drag ends with the border: one side whole, or a window grown
  // narrow, takes the border away under the pointer.
  const stop = useRef<() => void>(undefined)
  useEffect(() => () => stop.current?.(), [])
  // The share the column is drawn at now, whatever was asked: the
  // card's first track.
  const drawn = () => {
    const element = card.current
    if (!element || element.clientWidth === 0) return undefined
    const track = parseFloat(getComputedStyle(element).gridTemplateColumns)
    return Number.isFinite(track) ? track / element.clientWidth : undefined
  }

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    const element = card.current
    const from = drawn()
    if (event.button !== 0 || !element || from === undefined) return
    event.preventDefault()
    const handle = event.currentTarget
    handle.setPointerCapture(event.pointerId)
    const root = document.documentElement
    root.dataset.drag = "width"
    const was = element.style.getPropertyValue(AGENT_WIDTH)
    const x0 = event.clientX
    const width = element.clientWidth
    let moved = false
    let done = false

    // A move comes once a frame, and draws the card straight: the line
    // goes as far as the pointer went, from where it was.
    const move = (to: PointerEvent) => {
      moved = true
      element.style.setProperty(
        AGENT_WIDTH,
        draw(within(from + (to.clientX - x0) / width))
      )
    }
    const finish = (keep: boolean) => {
      if (done) return
      done = true
      stop.current = undefined
      handle.removeEventListener("pointermove", move)
      handle.removeEventListener("pointerup", up)
      handle.removeEventListener("lostpointercapture", lost)
      window.removeEventListener("keydown", onKey, true)
      delete root.dataset.drag
      setDragging(false)
      // The card draws what the engine keeps, so the drag's drawing goes
      // first: a share the engine keeps already, or refuses, draws
      // nothing anew.
      const kept = keep && moved ? drawn() : undefined
      if (was) element.style.setProperty(AGENT_WIDTH, was)
      else element.style.removeProperty(AGENT_WIDTH)
      if (kept !== undefined) onWidth(kept)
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
    const from = drawn()
    if (by === undefined || from === undefined) return
    event.preventDefault()
    onWidth(within(from + by))
  }

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label="The Agent's width"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={share === undefined ? undefined : Math.round(share * 100)}
      tabIndex={0}
      data-dragging={dragging ? "" : undefined}
      // On the panel's side of the line: the Thread's scrollbar is at
      // the other, and stays the pointer's.
      className="group/border absolute inset-y-0 left-(--agent-width) z-raised w-1.5 cursor-col-resize touch-none outline-none"
      onPointerDown={onPointerDown}
      onDoubleClick={() => onWidth(undefined)}
      onKeyDown={onKeyDown}
    >
      <span className="pointer-events-none absolute inset-y-0 left-0 w-px bg-foreground/30 opacity-0 transition-opacity duration-(--dur-fast) ease-(--ease) group-hover/border:opacity-100 group-focus-visible/border:opacity-100 group-data-dragging/border:opacity-100" />
    </div>
  )
}
