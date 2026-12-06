/**
 * A link as a QR code, for a phone's camera (ADR 0152, decision 3): drawn
 * as one path, dark on `paper` whatever the theme, as a camera reads it,
 * with the quiet margin the code needs round it.
 */
import { useMemo } from "react"
import { encode } from "uqr"
import { cn } from "@banda/ui/lib/utils"

/** The modules of quiet margin round the code, as the standard asks. */
const MARGIN = 4

export function QrCode({
  text,
  label,
  className,
}: {
  text: string
  /** What it says to someone who cannot see it. */
  label: string
  className?: string
}) {
  const { size, path } = useMemo(() => {
    // Medium error correction: a phone held at an angle still reads it.
    const { data, size } = encode(text, { ecc: "M", border: MARGIN })
    let path = ""
    data.forEach((row, y) =>
      row.forEach((dark, x) => {
        if (dark) path += `M${x} ${y}h1v1h-1z`
      })
    )
    return { size, path }
  }, [text])
  return (
    <svg
      role="img"
      aria-label={label}
      viewBox={`0 0 ${size} ${size}`}
      shapeRendering="crispEdges"
      className={cn("rounded-small bg-paper", className)}
    >
      <path d={path} className="fill-scrim" />
    </svg>
  )
}
