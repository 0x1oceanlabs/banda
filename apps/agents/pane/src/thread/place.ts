/**
 * Going from a step of the Task's Plan to where it last changed (ADR
 * 0163): the row of the Task's messages at that item, or the first one
 * drawn after it, as work a turn folded away has no row of its own. The
 * row is marked for a moment, so the eye finds it.
 */

import { type RefObject, useEffect, useRef } from "react"
import type { ItemId } from "@banda/contract/agents"
import { stopFollowing } from "@banda/ui/components/message-scroller"
import { afterMoves, cancelFrame } from "@banda/ui/lib/frames"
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
/** Any gesture of the Person's, anywhere in the window, ends that: they
 * move the chat themselves, by its scrollbar, its ↓, its minimap, a key
 * to their own messages, Find, or a message sent. */
const GESTURES = ["wheel", "touchstart", "pointerdown", "keydown"]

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
    // The row, found again by its id once it is drawn anew: a draft gives
    // its place to its message.
    let held = row
    const find = () => {
      if (!held.isConnected) held = rowOf(area, id) ?? held
      return held.isConnected ? held : undefined
    }
    // A Question's card, which a plan may stand above in its row: with its
    // answers, where it is too tall for the room under the peek. Answered,
    // the card goes and its row is what stays in place.
    const aim = (row: HTMLElement) => {
      const ask = row.querySelector("[data-ask]")
      const edge = view.getBoundingClientRect()
      const box = (ask ?? row).getBoundingClientRect()
      const under = box.top - edge.top - PEEK
      if (!ask) return view.scrollTop + under
      // When it just fits, give up the margin before hiding its title.
      const room = edge.height - box.height
      const foot = room < 0 ? FOOT : Math.min(FOOT, room)
      return view.scrollTop + Math.max(under, box.bottom - edge.bottom + foot)
    }
    // Else a reply that grows takes it back to what it followed.
    stopFollowing(view, true)
    settle(view, find, aim, still ? "auto" : "smooth")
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

/** Scrolls `view` to where `aim` says of the row `find` gives, and again
 * in each tick of the window's clock that moves it while there is one,
 * for `SETTLING` or until the Person's next gesture: by ticks, as a Pane
 * makes no size observer nor frame of its own (the window's architecture
 * test). */
function settle(
  view: HTMLElement,
  find: () => HTMLElement | undefined,
  aim: (row: HTMLElement) => number,
  behavior: ScrollBehavior
) {
  settling.get(view)?.()
  let top = aim(find()!)
  view.scrollTo({ top, behavior })
  const stop = new AbortController()
  const end = () => {
    stop.abort()
    cancelFrame(frame)
    clearTimeout(timer)
    if (settling.get(view) === end) settling.delete(view)
  }
  const again = () => {
    const row = find()
    if (!row) return end()
    const now = aim(row)
    if (Math.abs(now - top) > 1) {
      top = now
      view.scrollTo({ top, behavior })
    }
    frame = afterMoves(again)
  }
  let frame = afterMoves(again)
  const on = { capture: true, passive: true, signal: stop.signal }
  for (const kind of GESTURES) document.addEventListener(kind, end, on)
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
