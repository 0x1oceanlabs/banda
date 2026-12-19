import { HEADING, HeadingCount } from "@banda/ui/components/heading"
import { cn } from "@banda/ui/lib/utils"
import { ChevronRightIcon } from "lucide-react"
import { useContext } from "react"
import type { Block } from "../model/inbox"
import { pickProps } from "./usePick"
import { ViewContext } from "./view"

/**
 * A section's head, where every place stands in one list (ADR 0188): its
 * word and how many it holds. A click folds or unfolds it in the list's
 * view, which keeps what the Person turned; it is a stop of the pick, as
 * a group's header is, which ← folds and → or Enter unfolds. It is the
 * list's one heading (#4358), its chevron after its count: it shows under
 * the pointer, or picked by a key, while the section is open, and always
 * while it is folded, so what is hidden is seen (#2742, row 20).
 */
export function SectionHead({
  section,
  stop,
  picked,
}: {
  section: Extract<Block, { kind: "section" }>
  /** Its key as a stop of the pick. */
  stop: string
  /** The list's keys act on it. */
  picked: boolean
}) {
  const view = useContext(ViewContext)
  const { key, label, count, folded } = section
  return (
    <button
      type="button"
      aria-expanded={!folded}
      data-group={key}
      data-block={key}
      {...pickProps(stop, picked)}
      tabIndex={-1}
      className={cn(
        HEADING,
        "group/section w-full rounded-control text-left outline-none hover:text-foreground"
      )}
      // The focus stays where it was: on the list, or in a Pane.
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => view?.toggle(key)}
    >
      {label}
      {count !== undefined && <HeadingCount count={count} />}
      <ChevronRightIcon
        aria-hidden
        className={cn(
          "size-3 shrink-0 self-center transition-[rotate,opacity] duration-150 ease-(--ease)",
          !folded &&
            "rotate-90 opacity-0 group-hover/section:opacity-100 group-data-picked/section:opacity-100"
        )}
      />
    </button>
  )
}
