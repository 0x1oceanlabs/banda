import { useCallback, useEffect, useRef, useState } from "react"
import { Button } from "@banda/ui/components/button"
import { stopFollowing } from "@banda/ui/components/message-scroller"
import { cn } from "@banda/ui/lib/utils"

/** A message's height before it folds: nine lines of its words and the
 * bubble's padding, so a message of eight or nine lines shows whole, as
 * the count of 8 lines did, and one fold hides more than a line. */
export const MESSAGE = "max-h-[calc(var(--prose-leading)*9+1.25rem)]"

/** Lift the height limit for the current Find result only. A message
 * the Person opened by hand has no clamp, so stays open afterwards. */
export function useRevealMatch() {
  const open = useRef<Element | null>(null)
  const show = useCallback((hit?: Range) => {
    const next =
      hit?.startContainer.parentElement?.closest("[data-clamped]") ?? null
    if (open.current === next) return
    open.current?.removeAttribute("data-find-open")
    next?.setAttribute("data-find-open", "")
    open.current = next
  }, [])
  useEffect(() => () => show(), [show])
  return show
}

/** Long text in a Thread clamped to `height` until its Person opens it,
 * one look for a message, a plan and a sub-agent's report (#3643): its
 * end fades and "Show more" shows only while the text is more than its
 * box holds. The CSS in `@banda/ui`'s globals decides that from the box's
 * scroll, so nothing is measured or counted. Spread `scope` on what holds
 * both and `box(itsClasses)` on the text's box, and put `toggle` under it.
 * `fade` is how much of its end fades, less than `height`, so a box of
 * two lines keeps its first whole. */
export function useClamp(height: string, fade = "scroll-fade-b-10") {
  const [open, setOpen] = useState(false)
  return {
    scope: { "data-clamp-scope": "" },
    box: (className?: string) => ({
      "data-clamped": open ? undefined : "",
      // Its end fades only while it scrolls, as the clamp's button shows.
      className: cn(
        className,
        !open &&
          cn(
            height,
            "scroll-fade-b overflow-hidden [--scroll-fade-reveal:1px] data-[find-open]:max-h-none",
            fade
          )
      ),
    }),
    toggle: (
      <Button
        data-clamp-more={open ? undefined : ""}
        variant="ghost"
        size="xs"
        className="self-start text-muted-foreground"
        onClick={(event) => {
          // It grows downward even when the chat was following its end.
          if (!open) stopFollowing(event.currentTarget)
          setOpen(!open)
        }}
      >
        {open ? "Show less" : "Show more"}
      </Button>
    ),
  }
}
