/**
 * Going from a step of the Task's Plan to where it last changed (ADR
 * 0163): the row of the Task's messages at that item, or the first one
 * drawn after it, as work a turn folded away has no row of its own. The
 * row is marked for a moment, so the eye finds it.
 */

import { type RefObject, useEffect, useRef } from "react"
import type { ItemId } from "@banda/contract/agents"
import { stopFollowing } from "@banda/ui/components/message-scroller"
import { PEEK, rowOf } from "./ScrollPlace"

/** The box the Task's messages scroll in. */
const VIEW = "[data-slot=message-scroller-viewport]"
/** How long the row stays marked, in ms. */
const MARKED = 1200
/** The room under a card shown by its foot, in px, over the fade at the
 * view's end. */
const FOOT = 16
/** What marks it: the Transcript's rows fade a faint fill on it. */
export const MARK = "data-marked"

/** Takes the mark off the row that has it: one row is marked at a time,
 * the last one gone to. */
let unmark: (() => void) | undefined

/** Shows the row of `items` at `at`, or the first drawn after it, in the
 * messages inside `area`; whether there was one. */
export function goTo(
  area: HTMLElement,
  items: readonly { id: string }[],
  at: string
): boolean {
  const from = items.findIndex((item) => item.id === at)
  if (from < 0) return false
  for (const { id } of items.slice(from)) {
    const row = rowOf(area, id)
    if (!row) continue
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches
    // Under the peek a message the Person sends has, so the line before
    // it shows and the fade at the top does not cover it.
    const view = row.closest<HTMLElement>(VIEW)
    if (!view) return false
    const edge = view.getBoundingClientRect()
    // A Question's card, which a plan may stand above in its row: with its
    // answers, where it is too tall for the room under the peek.
    const ask = row.querySelector("[data-ask]")
    const box = (ask ?? row).getBoundingClientRect()
    const under = box.top - edge.top - PEEK
    const top =
      view.scrollTop +
      (ask ? Math.max(under, box.bottom - edge.bottom + FOOT) : under)
    // Else a reply that grows takes it back to what it followed.
    stopFollowing(view, true)
    view.scrollTo({ top, behavior: still ? "auto" : "smooth" })
    unmark?.()
    row.toggleAttribute(MARK, true)
    const timer = setTimeout(() => unmark?.(), MARKED)
    unmark = () => {
      clearTimeout(timer)
      row.toggleAttribute(MARK, false)
      unmark = undefined
    }
    return true
  }
  return false
}

/** How a step of the Plan goes to `at` in `area`, which shows `state`'s
 * entries. Before the page read (P4-1), the rest is read with `readAll`,
 * and it goes once the rest is drawn. */
export function useGoing(
  area: RefObject<HTMLElement | null>,
  state: { items: readonly { id: string }[]; earlier?: ItemId } | undefined,
  readAll: (all: boolean) => Promise<boolean>
) {
  const going = useRef<string | null>(null)
  const items = state?.items
  useEffect(() => {
    const at = going.current
    if (at !== null && area.current && goTo(area.current, items ?? [], at))
      going.current = null
  }, [area, items])
  const earlier = state?.earlier
  return (at: string) => {
    if (!area.current || goTo(area.current, items ?? [], at)) return
    if (earlier === undefined) return
    going.current = at
    void readAll(true)
  }
}
