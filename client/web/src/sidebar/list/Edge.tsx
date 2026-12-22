import {
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  useState,
} from "react"
import { type Marks, WidthMarks } from "@banda/ui/components/width-marks"
import { useBorderDrag } from "@banda/ui/hooks/use-border-drag"
import { remInPx } from "@banda/ui/lib/borders"
import { cancelFrame, onMove } from "@banda/ui/lib/frames"
import { dragged, HIDES, MIN, SET, WIDTH, widest } from "../model/width"

/**
 * The sidebar's right edge. The set widths show while dragged and
 * the edge holds at one when near it (#2742, row 53). Letting go past
 * the narrowest hides the sidebar. It comes back as wide as it was.
 * The keys size it too: ← and → a rem (with Shift, four), Home, End,
 * and Enter or a double-click for the default.
 */
export function Edge({
  width,
  columnMin,
  onWidth,
  onHide,
  onHiding,
  magnet,
}: {
  /** As wide as the sidebar is, in rem. */
  width: number
  /** The narrowest column, in rem, which the window keeps room for. */
  columnMin: number
  onWidth: (rem: number) => void
  onHide: () => void
  /** Whether letting go now would hide the sidebar. */
  onHiding: (hiding: boolean) => void
  /** How near a set width a drag holds there, in pixels. */
  magnet: number
}) {
  const start = useBorderDrag()
  const [drag, setDrag] = useState<{ rem: number; hides: boolean }>()
  const widestNow = () => widest(window.innerWidth / remInPx(), columnMin)

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    const root = document.documentElement
    // Drawn straight into the page while the pointer moves, once a frame,
    // and kept on letting go: the Shell draws again only then.
    const draw = (rem: number) =>
      root.style.setProperty("--sidebar-width", `${rem}rem`)
    const px = remInPx()
    const most = widestNow()
    const near = magnet / px
    let now = { rem: width, hides: false }
    let frame = 0

    const move = (by: number) => {
      const rem = width + by / px
      const hides = rem < HIDES
      if (hides !== now.hides) onHiding(hides)
      now = { rem: dragged(rem, most, SET, near), hides }
      frame ||= onMove(() => {
        frame = 0
        draw(now.rem)
        setDrag(now)
      })
    }
    const finish = (keep: boolean) => {
      cancelFrame(frame)
      setDrag(undefined)
      if (now.hides) onHiding(false)
      draw(keep && !now.hides ? now.rem : width)
      if (!keep) return
      if (now.hides) onHide()
      else onWidth(now.rem)
    }
    start(event, "width", move, finish)
  }

  const onKeyDown = (event: ReactKeyboardEvent) => {
    const by = event.shiftKey ? 4 : 1
    const most = widestNow()
    const to = {
      ArrowLeft: width - by,
      ArrowRight: width + by,
      Home: MIN,
      End: most,
      Enter: WIDTH,
    }[event.key]
    if (to === undefined) return
    event.preventDefault()
    onWidth(dragged(to, most))
  }

  return (
    <>
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label="Sidebar width"
        aria-valuemin={MIN}
        aria-valuemax={widestNow()}
        aria-valuenow={width}
        tabIndex={0}
        data-dragging={drag ? "" : undefined}
        className="group/edge absolute inset-y-0 left-[calc(var(--sidebar-width)-2px)] z-sidebar w-2 cursor-col-resize touch-none outline-none"
        onPointerDown={onPointerDown}
        onDoubleClick={() => onWidth(WIDTH)}
        onKeyDown={onKeyDown}
      >
        <span className="pointer-events-none absolute inset-y-0 left-0.5 w-px bg-foreground/30 opacity-0 transition-opacity duration-(--dur-fast) ease-(--ease) group-hover/edge:opacity-100 group-focus-visible/edge:opacity-100 group-data-dragging/edge:opacity-100" />
      </div>
      <WidthMarks now={drag && marksOf(drag, widestNow())} />
    </>
  )
}

/** The sidebar dragged to `rem`, as its marks say it: the
 * set widths there is room for, and how wide it is. */
function marksOf(
  { rem, hides }: { rem: number; hides: boolean },
  most: number
): Marks {
  return {
    dots: SET.filter((width) => width <= most).map((width) => ({
      at: `${width}rem`,
      held: !hides && width === rem,
    })),
    at: `${rem}rem`,
    says: hides ? "Let go to hide" : `${Math.round(rem * remInPx())} px`,
  }
}
