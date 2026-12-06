/**
 * Going from a step of the Task's Plan to where it last changed (ADR
 * 0163): the row of the Task's messages at that item, or the first one
 * drawn after it, as work a turn folded away has no row of its own. The
 * row is marked for a moment, so the eye finds it.
 */

import { PEEK } from "./ScrollPlace"

/** The box the Task's messages scroll in. */
const VIEW = "[data-slot=message-scroller-viewport]"
/** How long the row stays marked, in ms. */
const MARKED = 1200
/** What marks it: the Transcript's rows fade a faint fill on it. */
export const MARK = "data-marked"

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
    const row = area.querySelector<HTMLElement>(
      `[data-message-id="${CSS.escape(id)}"]`
    )
    if (!row) continue
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches
    // Under the peek a message the Person sends has, so the line before
    // it shows and the fade at the top does not cover it.
    const view = row.closest<HTMLElement>(VIEW)
    if (!view) return false
    const top =
      view.scrollTop +
      row.getBoundingClientRect().top -
      view.getBoundingClientRect().top -
      PEEK
    view.scrollTo({ top, behavior: still ? "auto" : "smooth" })
    row.toggleAttribute(MARK, true)
    setTimeout(() => row.toggleAttribute(MARK, false), MARKED)
    return true
  }
  return false
}
