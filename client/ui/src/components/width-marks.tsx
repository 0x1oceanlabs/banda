/**
 * The set widths a border of the new window holds at (#2742, row 53): a
 * small dot for each on the top edge, where the border would stand, the
 * one it is held at bright, and under the border a tag that says its
 * width. They come while `now` says so and fade as they were. Both the
 * card's border and the sidebar's edge draw them, each from its left; a
 * border that sizes heights, `down`, on the right edge from the top,
 * the tag left of it (#4201).
 */
import { cn } from "@banda/ui/lib/utils"
import { useState } from "react"

/** What they show: each place a length of CSS from the left, or the top. */
export type Marks = {
  dots: readonly { at: string; held: boolean }[]
  /** Where the border is, and what its tag says. */
  at: string
  says: string
}

export function WidthMarks({
  now,
  down = false,
}: {
  now: Marks | undefined
  down?: boolean
}) {
  // What they last showed, which they fade with.
  const [last, setLast] = useState(now)
  if (now && now !== last) setLast(now)
  const marks = now ?? last
  if (!marks) return null
  return (
    <div
      aria-hidden
      data-width-marks={now ? "shown" : "gone"}
      className={cn(
        "pointer-events-none absolute z-sidebar transition-opacity duration-(--dur) ease-(--ease) motion-reduce:transition-none",
        down ? "inset-y-0 right-0 w-0" : "inset-x-0 top-0 h-0",
        now ? "opacity-100 starting:opacity-0" : "opacity-0"
      )}
    >
      {marks.dots.map(({ at, held }) => (
        <span
          key={at}
          data-held={held || undefined}
          className={cn(
            "absolute size-1.25 rounded-full bg-foreground/30 transition-[scale,background-color] duration-(--dur-fast) ease-(--ease) data-held:scale-125 data-held:bg-foreground",
            down ? "right-1 -translate-y-1/2" : "top-1 -translate-x-1/2"
          )}
          style={down ? { top: at } : { left: at }}
        />
      ))}
      <span
        className={cn(
          "absolute rounded-full bg-foreground px-2 py-0.5 text-meta whitespace-nowrap text-background tabular-nums shadow-float",
          down ? "right-3.5 -translate-y-1/2" : "top-3.5 -translate-x-1/2"
        )}
        style={down ? { top: marks.at } : { left: marks.at }}
      >
        {marks.says}
      </span>
    </div>
  )
}
