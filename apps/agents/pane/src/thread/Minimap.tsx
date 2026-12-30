import { useEffect, useRef } from "react"
import { useMessageScroller } from "@banda/ui/components/message-scroller"
import { atEnd, OWN, rowOf } from "./ScrollPlace"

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
 * in the gutter (ADR 0058). In a Thread 40rem wide or more the marks
 * stand at its left edge without a hover, so the Person finds them
 * without knowing where to look. In a narrower one they fold away: a
 * handle of three strokes shows there whenever the scrollbar shows on
 * the right, for the Person's scroll and for a jump as a sent message's,
 * though not while the Thread follows a reply by itself, and the
 * pointer at that edge or keyboard focus unfolds the marks. Under a
 * finger, as on the phone, no
 * marks show, as they are a pointer's to hover and aim at, and a screen
 * reader still finds them (#4535). The keys go the same
 * way, in a Thread of any length: to the message before, or to the one
 * after and, past the last, to the Thread's end.
 */
export function Minimap({
  messages,
  viewport,
}: {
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
      if (by > 0 && atEnd(view)) return
      if (to !== undefined) scrollToMessage(shown[to]!.id, { align: "start" })
      else if (by > 0) scrollToEnd()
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
      className="group/marks absolute top-1/2 left-0 z-10 h-[min(60%,calc(var(--marks)*0.75rem))] w-4 -translate-y-1/2 pointer-coarse:sr-only"
      style={{ "--marks": messages.length } as React.CSSProperties}
    >
      <div
        data-slot="marks"
        className="flex h-full origin-left scale-y-30 flex-col opacity-0 transition-[opacity,scale] duration-(--dur-fast) group-focus-within/marks:scale-y-100 group-focus-within/marks:opacity-100 group-[:hover]/marks:scale-y-100 group-[:hover]/marks:opacity-100 motion-reduce:transition-none @min-[40rem]/thread:scale-y-100 @min-[40rem]/thread:opacity-100"
      >
        {messages.map(({ id, text }) => {
          const said = text.length > SAYS ? `${text.slice(0, SAYS)}…` : text
          return (
            <button
              key={id}
              type="button"
              aria-label={said}
              className="group/mark relative flex min-h-0 flex-1 items-center pl-1.5 outline-none"
              onClick={(event) => {
                if (event.detail) event.currentTarget.blur()
                scrollToMessage(id, { align: "start", behavior: "smooth" })
              }}
            >
              <span className="h-0.5 w-1.5 origin-left rounded-full bg-muted-foreground/40 transition-transform group-focus-visible/mark:scale-x-150 group-focus-visible/mark:bg-ring group-[:hover]/mark:scale-x-150 group-[:hover]/mark:bg-foreground motion-reduce:transition-none" />
              <span
                aria-hidden
                data-tip={said}
                className="pointer-events-none absolute left-full ml-2 hidden w-max max-w-[min(var(--container-xs),80cqw)] rounded-control bg-popover px-2.5 py-1.5 text-left text-meta wrap-anywhere text-popover-foreground shadow-float ring-1 ring-foreground/10 group-[:hover]/mark:block before:content-[attr(data-tip)] [nav:not(:hover)_button:focus-visible_&]:block"
              />
            </button>
          )
        })}
      </div>
      {/* The scroller's root says when it scrolls, as its scrollbar
          hears it, and when it follows a reply by itself: then the
          handle keeps still, also with the pointer moving over the
          chat, which the scrollbar takes for the Person's scroll. It
          goes by another property than the one that shows it, so
          neither rule has to win over the other. The root is named by
          its slot, with the handle's class on the right: a
          `group-data-` variant would restyle the whole Thread each time
          the root's state turns (#5092). */}
      <span
        aria-hidden
        data-slot="marks-handle"
        className="pointer-events-none absolute top-1/2 left-1.5 flex -translate-y-1/2 flex-col gap-1 opacity-0 transition-opacity duration-(--dur-fast) group-focus-within/marks:invisible group-[:hover]/marks:invisible motion-reduce:transition-none @min-[40rem]/thread:hidden [[data-slot=message-scroller][data-autoscrolling]_&]:invisible [[data-slot=message-scroller][data-scrolling]_&]:opacity-100"
      >
        {[0, 1, 2].map((stroke) => (
          <span
            key={stroke}
            className="h-0.5 w-1.5 rounded-full bg-muted-foreground/60"
          />
        ))}
      </span>
    </nav>
  )
}
