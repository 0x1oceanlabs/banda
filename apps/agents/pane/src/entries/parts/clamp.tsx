import { useEffect, useState } from "react"
import { Button } from "@banda/ui/components/button"
import { cn } from "@banda/ui/lib/utils"

/** A message's height before it folds: nine lines of its words and the
 * bubble's padding, so a message of eight or nine lines shows whole, as
 * the count of 8 lines did, and one fold hides more than a line. */
export const MESSAGE = "max-h-[calc(var(--prose-leading)*9+1.25rem)]"

/** What holds words back until they are asked for: long text, and a longer
 * table, which may stand in one. */
const FOLDS = ["[data-clamped]", "[data-table-box]"]

/** Opens what folds the result it is given, and folds it again at the
 * next. What the Person opened by hand stays open. */
export function revealer() {
  let open: Element[] = []
  return (hit?: Range) => {
    const at = hit?.startContainer.parentElement
    const next = FOLDS.flatMap((fold) => at?.closest(fold) ?? [])
    for (const one of open)
      if (!next.includes(one)) one.removeAttribute("data-find-open")
    for (const one of next) one.setAttribute("data-find-open", "")
    open = next
  }
}

/** One Find's {@link revealer}, which leaves all folded as it goes. */
export function useRevealMatch() {
  const [show] = useState(revealer)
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
        onClick={() => setOpen(!open)}
      >
        {open ? "Show less" : "Show more"}
      </Button>
    ),
  }
}
