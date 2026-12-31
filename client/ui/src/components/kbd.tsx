/** A key as a key cap, and a key with its mods, as shadcn/ui draws them. */
import type * as React from "react"
import { CornerDownLeftIcon } from "lucide-react"
import { type Key, keyCaps } from "../lib/keys"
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
          ? "text-meta"
          : "pointer-events-none inline-flex h-5 min-w-5 items-center justify-center gap-1 rounded-mark border bg-muted px-1 font-sans text-meta font-medium text-muted-foreground select-none [&_svg:not([class*='size-'])]:size-3.5",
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

/** An arrow key by its cap's name, as its sign. */
const ARROWS: Record<string, string> = {
  Left: "←",
  Right: "→",
  Up: "↑",
  Down: "↓",
}

/** A key as its caps, in the Banda menu: Alt, Shift, ↵; each a quiet fill
 * with no line. */
function KeyCaps({
  keyOf,
  ...props
}: Omit<React.ComponentProps<"span">, "children"> & { keyOf: Key }) {
  const { className, ...rest } = props
  return (
    <span
      data-slot="menu-key"
      className={cn("inline-flex items-center gap-0.5", className)}
      {...rest}
    >
      {keyCaps(keyOf).map((cap) => (
        <Kbd
          key={cap}
          className="border-transparent bg-foreground/8 text-inherit"
        >
          {cap === "Return" ? <CornerDownLeftIcon /> : (ARROWS[cap] ?? cap)}
        </Kbd>
      ))}
    </span>
  )
}

export { ARROWS, Kbd, KbdGroup, KeyCaps }
