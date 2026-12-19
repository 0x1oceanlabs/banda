import { Badge } from "./badge"

/** A new zoom, in the corner of what it zooms (`useZoom`). */
export function ZoomBadge({ zoom }: { zoom: number | null }) {
  if (zoom === null) return null
  return (
    <Badge
      variant="pill"
      role="status"
      aria-label="Zoom"
      className="pointer-events-none absolute top-2 right-3 z-10 shadow-float"
    >
      {Math.round(zoom * 100)}%
    </Badge>
  )
}
