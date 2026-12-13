import { cn } from "../lib/utils"

/**
 * An Arc's orb (ADR 0187; #2742, row 78): what says "an Arc" wherever one
 * is named, in the sidebar's folder and in its chat. It is still: nothing
 * of it moves, so it costs nothing while the window idles (ADR 0117).
 * Dim for an Arc whose machine is out of reach.
 */
export function ArcOrb({
  dim = false,
  className,
}: {
  dim?: boolean
  className?: string
}) {
  return (
    <span
      aria-hidden
      data-slot="arc-orb"
      className={cn(
        "size-4 shrink-0 rounded-full bg-radial-[at_35%_30%] from-foreground/90 to-foreground/20 ring-1 ring-foreground/15",
        dim && "opacity-40",
        className
      )}
    />
  )
}
