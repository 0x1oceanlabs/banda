/** A key as a key cap, and a key with its mods, as shadcn/ui draws them. */
import type * as React from "react"
import { cn } from "../lib/utils"

function Kbd({
  plain,
  className,
  ...props
}: React.ComponentProps<"kbd"> & {
  /** An inline hint in a field that already frames it (#5062). */
  plain?: boolean
}) {
  return (
    <kbd
      data-slot={plain ? undefined : "kbd"}
      className={cn(
        plain
          ? "text-small"
          : "pointer-events-none inline-flex h-5 min-w-5 items-center justify-center gap-1 rounded-small border bg-muted px-1 font-sans text-small font-medium text-muted-foreground select-none [&_svg:not([class*='size-'])]:size-3",
        className
      )}
      {...props}
    />
  )
}

function KbdGroup({ className, ...props }: React.ComponentProps<"span">) {
  return (
    <span
      data-slot="kbd-group"
      className={cn("inline-flex items-center gap-1", className)}
      {...props}
    />
  )
}

export { Kbd, KbdGroup }
