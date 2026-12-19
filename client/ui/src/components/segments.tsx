/**
 * Pick one of a few, side by side, in one track (#4386, Roma's B): the
 * track at 6% of the text, the one picked on the background with a line,
 * no shadow. A tab strip is `Tabs`; this sets a value.
 *
 * `Segments` is a `radiogroup` and each `Segment` a `radio`, as their
 * readers know them; one that shows a panel below takes `role="tab"`,
 * and then says `aria-selected`.
 */
import type * as React from "react"
import { cn } from "../lib/utils"

function Segments({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      role="radiogroup"
      data-slot="segments"
      className={cn(
        "inline-flex w-fit shrink-0 items-center gap-0.5 rounded-control bg-foreground/6 p-0.5",
        className
      )}
      {...props}
    />
  )
}

function Segment({
  checked,
  role = "radio",
  className,
  ...props
}: React.ComponentProps<"button"> & {
  /** The one in force. */
  checked: boolean
  role?: "radio" | "tab"
}) {
  return (
    <button
      type="button"
      role={role}
      {...(role === "tab"
        ? { "aria-selected": checked }
        : { "aria-checked": checked })}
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
