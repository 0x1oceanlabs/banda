/**
 * Keeping the reader's place when sizing a Task's words, and going
 * from a step of the Task's Plan to where it last changed (ADR
 * 0163): the row of the Task's messages at that item, or the first one
 * drawn after it, as work a turn folded away has no row of its own. The
 * row is marked for a moment, so the eye finds it.
 */

import { type RefObject, useEffect, useLayoutEffect, useRef } from "react"
import type { ItemId } from "@banda/contract/agents"
import { stopFollowing } from "@banda/ui/components/message-scroller"
import { useZoom } from "@banda/ui/hooks/use-zoom"
import { afterMoves, cancelFrame } from "@banda/ui/lib/frames"
import { focusedMatch } from "./Find"
import { AT_END, atEnd, PEEK, rowOf, underOf } from "./ScrollPlace"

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

/** The views a size's hold took off their end, each with what forgets
 * it. The scroller marks a view scrollable to its end only once it hears
 * that scroll, a frame or more later: a second size before then is no
 * trip to the end (#4567). It is forgotten once the scroller marks it,
 * the view is back at its end, or the Person moves it. */
const leftEnd = new WeakMap<HTMLElement, () => void>()

/** Takes `view` as left its end by a size's hold, as said above. A key
 * forgets nothing: the next size comes by one. */
function leaveEnd(view: HTMLElement) {
  if (leftEnd.has(view)) return
  const stop = new AbortController()
  const forget = () => {
    stop.abort()
    leftEnd.delete(view)
  }
  const on = { capture: true, passive: true, signal: stop.signal }
  for (const kind of GESTURES)
    if (kind !== "keydown") document.addEventListener(kind, forget, on)
  leftEnd.set(view, forget)
}

/** A selection's end (where Quote sits), a Find match or a focused control
 * tells us where the reader is while still in view. Otherwise hold the
 * character at the centre of the column, even inside a long reply. */
function holdReading(view: HTMLElement) {
  const doc = view.ownerDocument
  const selection = doc.getSelection()
  const range =
    selection?.rangeCount && !selection.isCollapsed
      ? selection.getRangeAt(0)
      : focusedMatch(view)
  // The arrow goes away as soon as the trip to the end starts. Let it
  // finish even when the browser kept the selection across the click.
  const marked = view.matches('[data-scrollable~="end"]')
  if (marked || atEnd(view)) leftEnd.get(view)?.()
  const up = marked || leftEnd.has(view)
  if (!up && (!range || !atEnd(view))) return
  const frame = view.getBoundingClientRect()
  const focus = doc.activeElement
  const mark = range ?? focus
  if (
    mark &&
    mark !== view &&
    view.contains(range?.commonAncestorContainer ?? focus)
  ) {
    const { bottom } = mark.getBoundingClientRect()
    if (bottom > frame.top && bottom <= frame.bottom)
      return () => {
        const by = mark.getBoundingClientRect().bottom - bottom
        if (!by) return
        if (!up) stopFollowing(view, true)
        view.scrollTop += by
        if (!up && !atEnd(view)) leaveEnd(view)
      }
  }

  // Keep the first line at the top when reading from the start.
  if (!up || view.scrollTop <= AT_END) return
  const column = view.querySelector("[data-chat]")
  if (!column) return
  const box = column.getBoundingClientRect()
  const x = box.left + box.width / 2
  const y = frame.top + frame.height / 2
  const caret = doc.caretPositionFromPoint?.(x, y)
  const hit = doc.elementFromPoint(x, y)
  if (!hit || !view.contains(hit)) return
  // A point between lines or on a picture keeps its place within it.
  const at = caret && view.contains(caret.offsetNode) && caret.getClientRect()
  const text = at && at.height && at.top <= y && y <= at.bottom
  const before = text ? at : hit.getBoundingClientRect()
  if (!before.height) return
  const fraction = (y - before.top) / before.height
  return () => {
    const after = text ? caret.getClientRect() : hit.getBoundingClientRect()
    if (after?.height) view.scrollTop += after.top + after.height * fraction - y
  }
}

/** Measure only on a zoom action and restore the place before paint. */
export function useThreadZoom(
  what: string,
  area?: RefObject<HTMLElement | null>
): ReturnType<typeof useZoom> {
  const zoom = useZoom(what)
  const restore = useRef<(() => void) | undefined>(undefined)
  useLayoutEffect(() => {
    if (!restore.current) return
    restore.current()
    restore.current = undefined
  })
  return {
    ...zoom,
    by(step) {
      const view = area?.current?.querySelector<HTMLElement>(VIEW)
      restore.current = view ? holdReading(view) : undefined
      zoom.by(step)
    },
  }
}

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
      // Below its place's own controls too, as the phone's bar (#4527).
      const bar = underOf(view)
      const under = box.top - edge.top - bar - PEEK
      if (!ask) return view.scrollTop + under
      // When it just fits, give up the margin before hiding its title.
      const room = edge.height - bar - box.height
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

/** How long `view` may stand at its end before it is sent off again, in
 * ms: a smooth scroll takes a few frames to leave. */
const HELD = 150

/** Scrolls `view` to where `aim` says of the row `find` gives, and again
 * in each tick of the window's clock that moves it while there is one,
 * for `SETTLING` or until the Person's next gesture: by ticks, as a Pane
 * makes no size observer nor frame of its own (the window's architecture
 * test). It goes again too, until it was there once, where its scroll was
 * stopped as it set off: the scroller takes a view still at its end for
 * one that follows it, and puts it back there as the last reply changes
 * its height. */
function settle(
  view: HTMLElement,
  find: () => HTMLElement | undefined,
  aim: (row: HTMLElement) => number,
  behavior: ScrollBehavior
) {
  settling.get(view)?.()
  let top = aim(find()!)
  view.scrollTo({ top, behavior })
  let there = false
  /** Since when it stands at its end, away from where it goes, and how
   * far down: a reply that grows takes it further down, not off. */
  let held: { at: number; from: number } | undefined
  const stop = new AbortController()
  const end = () => {
    stop.abort()
    cancelFrame(frame)
    clearTimeout(timer)
    if (settling.get(view) === end) settling.delete(view)
  }
  const again = (at: number) => {
    const row = find()
    if (!row) return end()
    const now = aim(row)
    const moved = Math.abs(now - top) > 1
    if (moved) top = now
    const last = view.scrollHeight - view.clientHeight
    const goal = Math.max(0, Math.min(top, last))
    there ||= Math.abs(goal - view.scrollTop) <= 1
    if (there || (held && view.scrollTop < held.from - AT_END)) held = undefined
    else if (atEnd(view)) held ??= { at, from: view.scrollTop }
    const stopped = held && at - held.at >= HELD
    if (stopped) {
      held = undefined
      stopFollowing(view, true)
    }
    if (moved || stopped) view.scrollTo({ top, behavior })
    frame = afterMoves(again)
  }
  let frame = afterMoves(again)
  const on = { capture: true, passive: true, signal: stop.signal }
  // Its own word to the scroller (`stopFollowing`) is no gesture.
  const gesture = ({ isTrusted, type }: Event) => {
    if (isTrusted || type !== "wheel") end()
  }
  for (const kind of GESTURES) document.addEventListener(kind, gesture, on)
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
