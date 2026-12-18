/**
 * The list's one row (#4325; the inventory's first item, #4085): what a
 * Task's card, a Pane's row, an Arc's line and a New line are drawn on,
 * to the design's look (`docs/design/README.md`, "The sidebar"). A row of
 * one line is 28 px. Under the pointer it takes a 5% fill, which comes at
 * once and goes over 100 ms (`HOVER_FILL`; ADR 0088, decision 2); the open
 * one's is 8%. Its acts stand over its right, in its time's place, at its
 * own inset. `rows.test.ts` holds that no row of the list draws its hover
 * or its height another way.
 */
import { cn } from "@banda/ui/lib/utils"
import type { MouseEvent, ReactNode } from "react"

/** The hover's fill, a layer under a row that fades: it shows where the
 * row, `data-row-fill`, or the row its acts stand in, is under the pointer
 * (`globals.css`). At once in, over 100 ms out, by its opacity alone. */
export const HOVER_FILL =
  "before:pointer-events-none before:absolute before:inset-0 before:-z-10 before:rounded-[inherit] before:bg-foreground/5 before:opacity-0 before:transition-opacity before:duration-100 before:ease-(--ease-exit)"

/** A row's surface, spread on the element that is the row: its fill
 * under the pointer, and the open one's; a row of one line is 28 px.
 * `classes` are the row's own, after it. */
export function rowLook(
  {
    current = false,
    one = true,
  }: {
    /** It is the one open, in front. */
    current?: boolean
    /** It is one line. */
    one?: boolean
  },
  ...classes: Parameters<typeof cn>
): { "data-row-fill": ""; className: string } {
  return {
    "data-row-fill": "",
    className: cn(
      "relative isolate rounded-control",
      HOVER_FILL,
      one && "min-h-7",
      current && "bg-foreground/8 before:hidden",
      ...classes
    ),
  }
}

/** A row's acts, over its right in its time's place, which show under
 * the pointer (`globals.css`, `[data-acts]`). Hidden from the keys and a
 * screen reader, which have the pick's keys and the menu's rows. */
export function RowActs({
  one = true,
  children,
}: {
  /** Over a row of one line, else over a card's first line. */
  one?: boolean
  children: ReactNode
}) {
  return (
    <span
      aria-hidden
      data-acts=""
      className={cn(
        "absolute right-2 flex items-center gap-0.5",
        // By the first line: in the middle of a row of one, 28 px.
        one ? "top-1" : "top-1.5"
      )}
    >
      {children}
    </span>
  )
}

/** What makes a Button one act of a row, spread on it: an icon that a
 * click runs, at 20 px, which takes no focus; its icon is `size-3.5`. */
export const ROW_ACT = {
  variant: "ghost",
  size: "icon-xs",
  tabIndex: -1,
  className: "size-5 text-muted-foreground",
  onMouseDown: (event: MouseEvent) => event.preventDefault(),
} as const
