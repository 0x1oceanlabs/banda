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
/** How long going keeps its row in place, in ms, as the rows on the way
 * take their room: a row never drawn counts as 10rem until it is, so the
 * row gone to moves after it was measured (#4101). */
const SETTLING = 3000
/** What the Person does in the chat, its scrollbar, its ↓ or its minimap
 * to move it themselves, which ends that. */
const OWN_MOVES = ["wheel", "touchstart", "pointerdown"]
/** The keys that scroll the chat, which end it too. */
const SCROLL_KEYS = new Set([
  "PageUp",
  "PageDown",
  "ArrowUp",
  "ArrowDown",
  "Home",
  "End",
  " ",
])

/** Takes the mark off the row that has it: one row is marked at a time,
 * the last one gone to. */
let unmark: (() => void) | undefined
/** Stops keeping the row gone to in place, for each chat's view. */
const settling = new WeakMap<HTMLElement, () => void>()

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
    // A Question's card, which a plan may stand above in its row: with its
    // answers, where it is too tall for the room under the peek. Answered,
    // the card goes and its row is what stays in place.
    const aim = () => {
      const ask = row.querySelector("[data-ask]")
      const edge = view.getBoundingClientRect()
      const box = (ask ?? row).getBoundingClientRect()
      const under = box.top - edge.top - PEEK
      return (
        view.scrollTop +
        (ask ? Math.max(under, box.bottom - edge.bottom + FOOT) : under)
      )
    }
    // Else a reply that grows takes it back to what it followed.
    stopFollowing(view, true)
    settle(view, row, aim, still ? "auto" : "smooth")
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

/** Scrolls `view` to where `aim` says, and again in each frame that moves
 * it while `row` is there, for `SETTLING` or until the Person moves the
 * chat: by frames, as a Pane makes no size observer of its own (the
 * window's architecture test). */
function settle(
  view: HTMLElement,
  row: HTMLElement,
  aim: () => number,
  behavior: ScrollBehavior
) {
  settling.get(view)?.()
  let top = aim()
  view.scrollTo({ top, behavior })
  const stop = new AbortController()
  const end = () => {
    stop.abort()
    cancelAnimationFrame(frame)
    clearTimeout(timer)
    if (settling.get(view) === end) settling.delete(view)
  }
  const again = () => {
    if (!row.isConnected) return end()
    const now = aim()
    if (Math.abs(now - top) > 1) {
      top = now
      view.scrollTo({ top, behavior })
    }
    frame = requestAnimationFrame(again)
  }
  let frame = requestAnimationFrame(again)
  const on = { passive: true, signal: stop.signal }
  for (const kind of OWN_MOVES)
    (view.parentElement ?? view).addEventListener(kind, end, on)
  view.addEventListener(
    "keydown",
    (event) => SCROLL_KEYS.has(event.key) && end(),
    on
  )
  const timer = setTimeout(end, SETTLING)
  settling.set(view, end)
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
