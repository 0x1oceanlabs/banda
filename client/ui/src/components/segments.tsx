/**
 * Pick one of a few, side by side, in one track (#4386, Roma's B): the
 * track at 6% of the text, the one picked on the background with a line,
 * no shadow. A tab strip is `Tabs`; this sets a value.
 *
 * `Segments` is a `radiogroup` and each `Segment` a `radio`, as their
 * readers know them, and keys them as a radio group: Tab stops at the one
 * picked, the arrows pick the next or the one before, round the ends.
 */
import type * as React from "react"
import { cn } from "../lib/utils"

/** How far each arrow moves the pick. */
const STEPS: Readonly<Record<string, number>> = {
  ArrowRight: 1,
  ArrowDown: 1,
  ArrowLeft: -1,
  ArrowUp: -1,
}

function Segments({
  className,
  onKeyDown,
  ...props
}: React.ComponentProps<"div">) {
  return (
    <div
      role="radiogroup"
      data-slot="segments"
      onKeyDown={(event) => {
        onKeyDown?.(event)
        if (!event.defaultPrevented) step(event)
      }}
      className={cn(
        "inline-flex w-fit shrink-0 items-center gap-0.5 rounded-control bg-foreground/6 p-0.5",
        className
      )}
      {...props}
    />
  )
}

/** The arrow `event` presses picks the next choice, or the one before. */
function step(event: React.KeyboardEvent<HTMLDivElement>) {
  const by = STEPS[event.key]
  if (by === undefined) return
  const choices = [
    ...event.currentTarget.querySelectorAll<HTMLButtonElement>(
      '[role="radio"]:not(:disabled)'
    ),
  ]
  const at = choices.findIndex((one) => one === document.activeElement)
  if (at < 0) return
  event.preventDefault()
  const next = choices[(at + by + choices.length) % choices.length]!
  next.focus()
  next.click()
}

function Segment({
  checked,
  className,
  ...props
}: React.ComponentProps<"button"> & {
  /** The one in force. */
  checked: boolean
}) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={checked}
      tabIndex={checked ? 0 : -1}
      data-slot="segment"
      data-checked={checked || undefined}
      className={cn(
        "inline-flex h-6 items-center justify-center gap-1.5 rounded-small px-2.5 text-meta whitespace-nowrap text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-50 data-checked:bg-background data-checked:text-foreground data-checked:inset-ring data-checked:inset-ring-border [&_svg]:size-3.5 [&_svg]:shrink-0",
        className
      )}
      {...props}
    />
  )
}

export { Segment, Segments }
