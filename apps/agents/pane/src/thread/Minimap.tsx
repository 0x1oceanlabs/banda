import { useEffect, useRef } from "react"
import { useMessageScroller } from "@banda/ui/components/message-scroller"
import { cn } from "@banda/ui/lib/utils"
import { AT_END, OWN, rowOf } from "./ScrollPlace"

/** From this many messages a Thread is long enough for a minimap. */
const FROM = 3
/** How much of a message its mark says. */
const SAYS = 80

/** How far from the view's top a message's top still counts as there,
 * in px: the scroller stops a message a little under the top, and the
 * shortest message is taller than this. */
const THERE = 32

/** Which of the messages, by the tops they have from the view's top, a
 * step `by` from what shows goes to: the last above the view's top, or
 * the first below it. None when there is none that way. */
export function stepTo(tops: number[], by: -1 | 1): number | undefined {
  const to =
    by < 0
      ? tops.findLastIndex((top) => top < -THERE)
      : tops.findIndex((top) => top > THERE)
  return to < 0 ? undefined : to
}

/**
 * A minimap of what the Person sent, as T3 Code's (ADR 0010, decision
 * 9): a mark for each message down the Thread's edge, which names it and
 * goes to it. Inside the Thread's message scroller, in a lane of its own
 * in the gutter (ADR 0058). In a Task card, the left edge reveals the
 * marks on hover or keyboard focus. The keys go the same
 * way, in a Thread of any length: to the message before, or to the one
 * after and, past the last, to the Thread's end.
 */
export function Minimap({
  card,
  messages,
  viewport,
}: {
  card: boolean
  messages: { id: string; text: string }[]
  viewport: React.RefObject<HTMLElement | null>
}) {
  const { scrollToMessage, scrollToEnd } = useMessageScroller()
  const ids = useRef<string[]>([])
  useEffect(() => {
    ids.current = messages.map(({ id }) => id)
  })
  useEffect(() => {
    const view = viewport.current
    if (!view) return
    const go = (event: Event) => {
      const by = (event as CustomEvent<-1 | 1>).detail
      const from = view.getBoundingClientRect().top
      const shown = ids.current.flatMap((id) => {
        const item = rowOf(view, id)
        return item
          ? [{ id, top: item.getBoundingClientRect().top - from }]
          : []
      })
      const to = stepTo(
        shown.map(({ top }) => top),
        by
      )
      // At its end a step on has nowhere to go: a message that shows
      // there already stays where it is.
      const { scrollHeight, scrollTop, clientHeight } = view
      const atEnd = scrollHeight - scrollTop - clientHeight <= AT_END
      if (by > 0 && (atEnd || to === undefined)) {
        if (atEnd) return
        scrollToEnd()
      } else if (to !== undefined)
        scrollToMessage(shown[to]!.id, { align: "start" })
      else return
      // It went: the one who asked is told so.
      event.preventDefault()
    }
    view.addEventListener(OWN, go)
    return () => view.removeEventListener(OWN, go)
  }, [viewport, scrollToMessage, scrollToEnd])
  if (messages.length < FROM) return null
  return (
    <nav
      aria-label="Your messages"
      className={cn(
        "absolute top-1/2 z-10 flex h-[min(60%,calc(var(--marks)*0.75rem))] -translate-y-1/2 flex-col",
        card
          ? "left-0 w-4 opacity-0 transition-opacity duration-(--dur-fast) focus-within:opacity-100 motion-reduce:transition-none [&:hover]:opacity-100"
          : "right-1.5"
      )}
      style={{ "--marks": messages.length } as React.CSSProperties}
    >
      {messages.map(({ id, text }) => {
        const said = text.length > SAYS ? `${text.slice(0, SAYS)}…` : text
        return (
          <button
            key={id}
            type="button"
            aria-label={said}
            title={card ? undefined : said}
            className={cn(
              "group/mark flex min-h-0.5 flex-1 items-center outline-none",
              card ? "relative min-h-0 pl-1.5" : "justify-end"
            )}
            onClick={(event) => {
              if (card && event.detail) event.currentTarget.blur()
              scrollToMessage(id, { align: "start", behavior: "smooth" })
            }}
          >
            <span
              className={cn(
                "h-0.5 w-1.5 rounded-full bg-muted-foreground/40 group-focus-visible/mark:bg-ring",
                card
                  ? "origin-left transition-transform group-focus-visible/mark:scale-x-150 group-[:hover]/mark:scale-x-150 group-[:hover]/mark:bg-foreground motion-reduce:transition-none"
                  : "transition-all group-hover/mark:w-2.5 group-hover/mark:bg-foreground group-focus-visible/mark:w-2.5"
              )}
            />
            {card && (
              <span
                aria-hidden
                data-tip={said}
                className="pointer-events-none absolute left-full ml-2 hidden w-max max-w-[min(var(--container-xs),80cqw)] rounded-control bg-popover px-2.5 py-1.5 text-left text-meta wrap-anywhere text-popover-foreground shadow-float ring-1 ring-foreground/10 group-[:hover]/mark:block before:content-[attr(data-tip)] [nav:not(:hover)_button:focus-visible_&]:block"
              />
            )}
          </button>
        )
      })}
    </nav>
  )
}
