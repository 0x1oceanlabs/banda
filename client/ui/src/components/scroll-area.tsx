"use client"

import { ScrollArea as ScrollAreaPrimitive } from "@base-ui/react/scroll-area"
import { cn } from "../lib/utils"

function ScrollArea({
  className,
  children,
  stop = true,
  ...props
}: ScrollAreaPrimitive.Root.Props & {
  /** Whether the viewport is a Tab stop of its own while it scrolls, as a
   * scroller with nothing to focus in it must be. Not where what it holds
   * takes the focus and scrolls by its keys, as a list does: Tab would
   * stop twice. */
  stop?: boolean
}) {
  return (
    <ScrollAreaPrimitive.Root
      data-slot="scroll-area"
      className={cn("relative", className)}
      {...props}
    >
      <ScrollAreaPrimitive.Viewport
        data-slot="scroll-area-viewport"
        {...(stop ? {} : { tabIndex: -1 })}
        className={cn(
          "size-full rounded-[inherit] transition-[color,box-shadow] outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-1 focus-visible:ring-inset",
          // The scrollbar lies over the viewport's right edge: while it
          // shows, the viewport keeps that edge free, so it never draws
          // over what scrolls, a card's hover or a row's end.
          "data-has-overflow-y:pr-(--app-scrollbar-width)",
          // Where more is above or below, what scrolls fades out at that
          // end instead of being cut by a line. The viewport fades, not
          // the root, so the scrollbar stays whole; the mask cuts what
          // lies outside the viewport, so its focus ring is drawn inside.
          "data-overflow-y-end:mask-b-from-[calc(100%-var(--scroll-fade))] data-overflow-y-start:mask-t-from-[calc(100%-var(--scroll-fade))]"
        )}
      >
        {/* The content is watched apart from the viewport: when it grows
            or shrinks inside a viewport that keeps its size (a sidebar tab
            switched for a shorter one), the scrollbar follows, and none
            stays drawn over a list that no longer scrolls. It is as wide
            as the viewport, not as its widest line, so a line too long is
            cut short rather than scrolled sideways. */}
        <ScrollAreaPrimitive.Content style={{ minWidth: 0 }}>
          {children}
        </ScrollAreaPrimitive.Content>
      </ScrollAreaPrimitive.Viewport>
      <ScrollBar />
      <ScrollAreaPrimitive.Corner />
    </ScrollAreaPrimitive.Root>
  )
}

function ScrollBar({
  className,
  orientation = "vertical",
  ...props
}: ScrollAreaPrimitive.Scrollbar.Props) {
  return (
    <ScrollAreaPrimitive.Scrollbar
      data-slot="scroll-area-scrollbar"
      data-orientation={orientation}
      orientation={orientation}
      className={cn(
        // As wide as every scrollbar of the window (`--app-scrollbar-width`,
        // the terminal's and the page's own), with a thin thumb inside.
        "flex touch-none p-px select-none data-horizontal:h-(--app-scrollbar-width) data-horizontal:flex-col data-vertical:h-full data-vertical:w-(--app-scrollbar-width)",
        className
      )}
      {...props}
    >
      <ScrollAreaPrimitive.Thumb
        data-slot="scroll-area-thumb"
        className="relative flex-1 rounded-full bg-(--app-scrollbar-thumb) transition-colors duration-(--dur-fast) ease-(--ease) hover:bg-(--app-scrollbar-thumb-hover) active:bg-(--app-scrollbar-thumb-hover)"
      />
    </ScrollAreaPrimitive.Scrollbar>
  )
}

export { ScrollArea, ScrollBar }
