import * as React from "react"
import { ScrollArea } from "@base-ui/react/scroll-area"
import {
  MessageScroller as MessageScrollerPrimitive,
  useMessageScroller,
  useMessageScrollerScrollable,
  useMessageScrollerVisibility,
} from "@shadcn/react/message-scroller"
import { cn } from "../lib/utils"
import { ScrollBar } from "./scroll-area"

import { Button } from "@banda/ui/components/button"
import { ArrowDownIcon } from "lucide-react"

function MessageScrollerProvider(
  props: React.ComponentProps<typeof MessageScrollerPrimitive.Provider>
) {
  return <MessageScrollerPrimitive.Provider {...props} />
}

// Both primitives share the same root, viewport and content nodes. The
// overlay takes no room from the column, even while the thumb is dragged.
const Overlay = React.createContext(false)

// A drag or wheel on the overlay is outside the viewport. Let the
// scroller stop following a growing reply just as it does on a wheel.
function onBar(bar: Element, deltaY: number) {
  const view = bar.parentElement?.querySelector(
    ":scope > [data-slot=message-scroller-viewport]"
  )
  // A wheel that goes no way up or down still stops, and holds nothing.
  if (view) tell(view, deltaY || -1)
}

function MessageScroller({
  overlay = false,
  className,
  children,
  ...props
}: React.ComponentProps<typeof MessageScrollerPrimitive.Root> & {
  overlay?: boolean
}) {
  const root = (
    <MessageScrollerPrimitive.Root
      data-slot="message-scroller"
      className={cn(
        "group/message-scroller relative flex size-full min-h-0 flex-col overflow-hidden",
        className
      )}
      {...props}
    >
      {children}
      {overlay && (
        <ScrollBar
          onPointerDownCapture={(event) => {
            if (event.button === 0) onBar(event.currentTarget, -1)
          }}
          onWheelCapture={(event) => onBar(event.currentTarget, event.deltaY)}
          className="opacity-0 transition-opacity duration-(--dur-fast) active:opacity-100 data-scrolling:opacity-100 motion-reduce:transition-none [&:hover]:opacity-100"
        />
      )}
    </MessageScrollerPrimitive.Root>
  )
  return overlay ? (
    <Overlay value>
      <ScrollArea.Root render={root} />
    </Overlay>
  ) : (
    root
  )
}

function MessageScrollerViewport({
  className,
  ...props
}: React.ComponentProps<typeof MessageScrollerPrimitive.Viewport>) {
  // It takes the focus, so keys scroll it, yet draws no ring: its edges
  // are its Pane's, whose own border says it has the focus, and a ring
  // showed as a stray line over the composer.
  const viewport = (
    <MessageScrollerPrimitive.Viewport
      data-slot="message-scroller-viewport"
      className={cn(
        "size-full min-h-0 min-w-0 scroll-fade scrollbar-gutter-stable overflow-y-auto overscroll-contain contain-content outline-none scroll-fade-16 data-pending-scroll:invisible data-autoscrolling:[&::-webkit-scrollbar-thumb]:bg-transparent",
        className
      )}
      {...props}
    />
  )
  return React.useContext(Overlay) ? (
    <ScrollArea.Viewport render={viewport} />
  ) : (
    viewport
  )
}

function MessageScrollerContent({
  className,
  ...props
}: React.ComponentProps<typeof MessageScrollerPrimitive.Content>) {
  const content = (
    <MessageScrollerPrimitive.Content
      data-slot="message-scroller-content"
      className={cn("flex h-max min-h-full flex-col gap-6", className)}
      {...props}
    />
  )
  return React.useContext(Overlay) ? (
    <ScrollArea.Content role="log" style={{ minWidth: 0 }} render={content} />
  ) : (
    content
  )
}

function MessageScrollerItem({
  className,
  scrollAnchor = false,
  ...props
}: React.ComponentProps<typeof MessageScrollerPrimitive.Item>) {
  return (
    <MessageScrollerPrimitive.Item
      data-slot="message-scroller-item"
      scrollAnchor={scrollAnchor}
      className={cn(
        "min-w-0 shrink-0 [contain-intrinsic-size:auto_10rem] [content-visibility:auto]",
        className
      )}
      {...props}
    />
  )
}

function MessageScrollerButton({
  direction = "end",
  className,
  children,
  render,
  variant = "secondary",
  size = "icon-sm",
  ...props
}: React.ComponentProps<typeof MessageScrollerPrimitive.Button> &
  Pick<React.ComponentProps<typeof Button>, "variant" | "size">) {
  return (
    <MessageScrollerPrimitive.Button
      data-slot="message-scroller-button"
      data-direction={direction}
      data-variant={variant}
      data-size={size}
      direction={direction}
      className={cn(
        "absolute inset-s-1/2 -translate-x-1/2 border-border bg-background text-foreground transition-[translate,scale,opacity] duration-200 hover:bg-muted hover:text-foreground data-[active=false]:pointer-events-none data-[active=false]:scale-95 data-[active=false]:opacity-0 data-[active=false]:duration-400 data-[active=false]:ease-[cubic-bezier(0.7,0,0.84,0)] data-[active=true]:translate-y-0 data-[active=true]:scale-100 data-[active=true]:opacity-100 data-[active=true]:ease-[cubic-bezier(0.23,1,0.32,1)] data-[direction=end]:bottom-4 data-[direction=end]:data-[active=false]:translate-y-full data-[direction=start]:top-4 data-[direction=start]:data-[active=false]:-translate-y-full rtl:translate-x-1/2 data-[direction=start]:[&_svg]:rotate-180",
        className
      )}
      render={render ?? <Button variant={variant} size={size} />}
      {...props}
    >
      {children ?? (
        <>
          <ArrowDownIcon />
          <span className="sr-only">
            {direction === "end" ? "Scroll to end" : "Scroll to start"}
          </span>
        </>
      )}
    </MessageScrollerPrimitive.Button>
  )
}

/**
 * Tells the scroller around `from` that the Person moved its view, as a
 * scroll of theirs does: it stops following its end, so what they open
 * there grows downward and nothing above it moves, until they are back at
 * the end. The scroller hears that only from a wheel, a touch or a key on
 * its viewport, so it is told by a wheel that moves nothing. `up` says
 * the move it tells of goes up, as a Thread's place hears a hand's
 * (ADR 0094, decision 2).
 * Without `up`, as what opens tells it, the stop holds while the view
 * stays at the end and the content's end does not move (#4891), and
 * cancels a pending follow of the latest reply without marking the view
 * as scrolled up by hand.
 */
function stopFollowing(from: Element, up = false) {
  const view = from.closest("[data-slot=message-scroller-viewport]")
  if (view) tell(view, up ? -1 : 0)
}

/** Tells the scroller whose viewport is `view` of a move by `deltaY`.
 * Our patch of it holds a stop told with 0 while the view stays at its
 * end and its content's end does not move: still at the end, it would take
 * its next measure for the Person's coming back, and what opens would
 * pull the view. Any other stops as a hand's wheel does. */
function tell(view: Element, deltaY: number) {
  view.dispatchEvent(new WheelEvent("wheel", { bubbles: true, deltaY }))
}

export {
  stopFollowing,
  MessageScrollerProvider,
  MessageScroller,
  MessageScrollerViewport,
  MessageScrollerContent,
  MessageScrollerItem,
  MessageScrollerButton,
  useMessageScroller,
  useMessageScrollerScrollable,
  useMessageScrollerVisibility,
}
