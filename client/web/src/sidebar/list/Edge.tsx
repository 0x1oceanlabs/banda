import {
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  useState,
} from "react"
import { useBorderDrag } from "@banda/ui/hooks/use-border-drag"
import { remInPx } from "@banda/ui/lib/borders"
import { cancelFrame, onMove } from "@banda/ui/lib/frames"
import { dragged, HIDES, MIN, WIDTH, widest } from "../model/width"

/**
 * The sidebar's right edge. Dragged, it goes as far as the hand, with no
 * set width to hold it and nothing drawn over it (#5717). Letting go
 * past the narrowest hides the sidebar, drawn faint meanwhile. It comes
 * back as wide as it was. The keys size it too: ← and → a rem (with
 * Shift, four), Home, End, and Enter or a double-click for the default.
 */
export function Edge({
  width,
  columnMin,
  onWidth,
  onHide,
  onHiding,
}: {
  /** As wide as the sidebar is, in rem. */
  width: number
  /** The narrowest column, in rem, which the window keeps room for. */
  columnMin: number
  onWidth: (rem: number) => void
  onHide: () => void
  /** Whether letting go now would hide the sidebar. */
  onHiding: (hiding: boolean) => void
}) {
  const start = useBorderDrag()
  const [dragging, setDragging] = useState(false)
  const widestNow = () => widest(window.innerWidth / remInPx(), columnMin)

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    const style = document.documentElement.style
    const px = remInPx()
    const most = widestNow()
    let now = { rem: width, hides: false }
    let frame = 0

    const move = (by: number) => {
      const rem = width + by / px
      const hides = rem < HIDES
      if (hides !== now.hides) onHiding(hides)
      now = { rem: dragged(rem, most), hides }
      frame ||= onMove(() => {
        frame = 0
        // A key can change the kept width while the pointer is down.
        style.setProperty("--sidebar-preview", `${now.rem}rem`)
      })
    }
    const finish = (keep: boolean) => {
      cancelFrame(frame)
      setDragging(false)
      if (now.hides) onHiding(false)
      style.removeProperty("--sidebar-preview")
      if (!keep) return
      if (now.hides) onHide()
      else onWidth(now.rem)
    }
    if (start(event, "width", move, finish)) setDragging(true)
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
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label="Sidebar width"
      aria-valuemin={MIN}
      aria-valuemax={widestNow()}
      aria-valuenow={width}
      tabIndex={0}
      data-dragging={dragging ? "" : undefined}
      className="group/edge absolute inset-y-0 left-[calc(var(--sidebar-width)-2px)] z-sidebar w-2 cursor-col-resize touch-none outline-none"
      onPointerDown={onPointerDown}
      onDoubleClick={() => onWidth(WIDTH)}
      onKeyDown={onKeyDown}
    >
      <span className="pointer-events-none absolute inset-y-0 left-0.5 w-px bg-foreground/30 opacity-0 transition-opacity duration-(--dur-fast) ease-(--ease) group-hover/edge:opacity-100 group-focus-visible/edge:opacity-100 group-data-dragging/edge:opacity-100" />
    </div>
  )
}
