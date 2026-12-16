/**
 * A tab of the side panel carried by the pointer (#2742, rows 41 and 51):
 * it lifts and tilts under it, its row's other tabs slide apart to leave
 * a cell of its width where it would stand, and let go it flies into the
 * cell. While the panel is one tile, its lower half takes it as a new
 * one. It keeps nothing: what the drop asks is the card's rule
 * (`tabMoved`), and Esc puts the tab back. A press that does not move is
 * the tab's click.
 *
 * The tab under the pointer is a copy of the one lifted, over the page,
 * as a row scrolls and would cut it; the others slide by `translate`.
 */
import { THRESHOLD } from "@banda/ui/lib/borders"
import { swallowClick } from "@banda/ui/lib/swallow-click"
import { cn } from "@banda/ui/lib/utils"
import {
  type PointerEvent as ReactPointerEvent,
  type RefObject,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react"
import type { TabSpot } from "../tiling/card"

/** A tab as its row lays it out, from the row's left, in pixels; `last`,
 * it stands after every one put there, as a Thread beside. */
export type TabBox = { id: string; left: number; width: number; last?: true }

/** What the rows draw while a tab is carried. */
export type Carry = {
  /** The tab, by its Pane. */
  entry: string
  /** Where it would stand now; none past the panel's sides. */
  spot: TabSpot | undefined
  /** The rows as they stood when it was lifted. */
  rows: readonly (readonly TabBox[])[]
  /** The panel is one tile that its tab may split. */
  splits: boolean
}

/** The room between two tabs (`gap-1`), in pixels. */
const GAP = 4
/** How far past the panel's sides it still holds a tab, in pixels. */
const PAST = 40

/** Where a tab whose middle is at `middle` stands in `row`: after every
 * other whose middle is left of it. */
export const placeIn = (
  row: readonly TabBox[],
  entry: string,
  middle: number
): number =>
  row.filter(
    (one) => one.id !== entry && !one.last && one.left + one.width / 2 < middle
  ).length

/**
 * How far each tab of row `tile` slides while one is carried, and the
 * cell it leaves there, if the tab would stand in that row: the ones
 * after where it was close up, and the ones after where it goes make
 * room.
 */
export function slidesOf(
  { entry, spot, rows }: Carry,
  tile: number
): { by: ReadonlyMap<string, number>; cell?: { left: number; width: number } } {
  const row = rows[tile] ?? []
  const from = row.findIndex((one) => one.id === entry)
  const width = rows.flat().find((one) => one.id === entry)?.width ?? 0
  const at = spot !== "below" && spot?.tile === tile ? spot.at : undefined
  const others = row.filter((one) => one.id !== entry)
  const closed = (one: TabBox) =>
    from >= 0 && one.left > row[from].left ? -(width + GAP) : 0
  const by = new Map(
    others.map((one, i) => [
      one.id,
      closed(one) + (at !== undefined && i >= at ? width + GAP : 0),
    ])
  )
  if (at === undefined) return { by }
  const before = others[at - 1]
  const first = row[0]?.left ?? 0
  const left = before
    ? before.left + closed(before) + before.width + GAP
    : first
  return { by, cell: { left, width } }
}

/** What a carry hears of its pointer. */
type PointerName =
  "pointermove" | "pointerup" | "pointercancel" | "lostpointercapture"

/** The panel's rows of tabs, as `data-tabs` says which. */
const rowsIn = (card: HTMLElement) => [
  ...card.querySelectorAll<HTMLElement>("[data-tabs]"),
]

/** The tabs of `row` that make room, all but the details'. */
const tabsIn = (row: HTMLElement) => [
  ...row.querySelectorAll<HTMLElement>("[data-carries], [data-last]"),
]

export function useCarry(
  card: RefObject<HTMLElement | null>,
  splits: (entry: string) => boolean,
  onDrop: (entry: string, spot: TabSpot) => void,
  /** The tabs there are, tile by tile: the rows are measured as a tab is
   * lifted, so one that comes, goes or moves ends the carry. */
  tabs: string
) {
  const [carry, setCarry] = useState<Carry>()
  const stop = useRef<() => void>(undefined)
  useEffect(() => () => stop.current?.(), [tabs])
  // The last drawn, so a tab's press is the same function between draws.
  const now = useRef({ splits, onDrop })
  useEffect(() => {
    now.current = { splits, onDrop }
  })

  const lift = useCallback(
    (event: ReactPointerEvent<HTMLElement>, entry: string) => {
      const tab = event.currentTarget.closest<HTMLElement>("[data-carries]")
      const root = card.current
      if (event.button !== 0 || event.pointerType === "touch") return
      if (!tab || !root) return
      const handle = event.currentTarget
      const { pointerId, clientX: x0, clientY: y0 } = event
      const box = tab.getBoundingClientRect()
      const rows = rowsIn(root)
      let carried: Carry | undefined
      let fly: HTMLElement | undefined
      const heard = new AbortController()

      // From the press on: a quick one's first move is past the tab, which
      // would not hear it.
      handle.setPointerCapture(pointerId)
      const start = () => {
        fly = flying(tab, box)
        document.documentElement.dataset.drag = "move"
        carried = {
          entry,
          spot: undefined,
          rows: rows.map(boxesOf),
          splits: now.current.splits(entry),
        }
      }
      const spotAt = (x: number, y: number): TabSpot | undefined => {
        const panel = root.getBoundingClientRect()
        const tops = rows.map((row) => row.getBoundingClientRect())
        const first = tops[0]
        if (!carried || x < first.left - PAST || x > panel.right + PAST)
          return undefined
        if (carried.splits && y > (first.bottom + panel.bottom) / 2)
          return "below"
        const off = (row: DOMRect) => Math.max(row.top - y, 0, y - row.bottom)
        const tile = off(tops[0]) <= off(tops[1] ?? tops[0]) ? 0 : 1
        const middle = box.left + x - x0 + box.width / 2
        const within = middle - tops[tile].left + rows[tile].scrollLeft
        return { tile, at: placeIn(carried.rows[tile], entry, within) }
      }
      const move = (to: PointerEvent) => {
        const [dx, dy] = [to.clientX - x0, to.clientY - y0]
        const first = !carried
        if (first && Math.hypot(dx, dy) < THRESHOLD) return
        if (first) start()
        fly!.style.translate = `${dx}px ${dy}px`
        const spot = spotAt(to.clientX, to.clientY)
        if (carried && (first || !sameSpot(spot, carried.spot)))
          setCarry((carried = { ...carried, spot }))
      }
      const finish = (keep: boolean, released = true) => {
        stop.current = undefined
        heard.abort()
        if (!carried) return
        delete document.documentElement.dataset.drag
        swallowClick(released)
        const to = keep ? carried.spot : undefined
        land(fly!, box, to === undefined ? undefined : landing(root, to))
        setCarry(undefined)
        if (to !== undefined) now.current.onDrop(entry, to)
      }
      const onKey = (key: KeyboardEvent) => {
        if (key.key !== "Escape" || !carried) return
        key.preventDefault()
        key.stopPropagation()
        finish(false, false)
      }
      // The window's, as the tab may go while it is carried: its Pane
      // closed by an Agent, or another Task in the card.
      const on = (name: PointerName, act: (to: PointerEvent) => void) =>
        window.addEventListener(
          name,
          (to) => to.pointerId === pointerId && act(to),
          { signal: heard.signal }
        )
      on("pointermove", move)
      on("pointerup", () => finish(true))
      on("pointercancel", () => finish(false))
      on("lostpointercapture", () => finish(false))
      window.addEventListener("keydown", onKey, {
        signal: heard.signal,
        capture: true,
      })
      stop.current = () => finish(false)
    },
    [card]
  )
  return { carry, lift }
}

const sameSpot = (a: TabSpot | undefined, b: TabSpot | undefined) =>
  a === b ||
  (typeof a === "object" &&
    typeof b === "object" &&
    a.tile === b.tile &&
    a.at === b.at)

const boxesOf = (row: HTMLElement): TabBox[] =>
  tabsIn(row).map((tab) => ({
    id: tab.dataset.carries ?? tab.dataset.last!,
    left: tab.offsetLeft,
    width: tab.offsetWidth,
    ...(tab.dataset.last !== undefined && { last: true }),
  }))

/** The look of the copy: over everything, lifted and tilted, and flat
 * again as it lands. */
const CARRIED =
  "pointer-events-none fixed z-carried scale-108 -rotate-2 bg-popover text-ui text-foreground shadow-tile ring-1 ring-border transition-[scale,rotate] duration-(--dur-fast) ease-(--ease) in-data-still:transition-none motion-reduce:transition-none starting:scale-100 starting:rotate-0 data-[carried=landing]:scale-100 data-[carried=landing]:rotate-0 data-[carried=landing]:transition-[translate,scale,rotate] data-[carried=landing]:duration-(--dur) in-data-still:data-[carried=landing]:transition-none motion-reduce:data-[carried=landing]:transition-none"

/** A copy of `tab` over the page, where it stands. It is only a picture:
 * nothing finds it by a name, and it takes no press. */
function flying(tab: HTMLElement, box: DOMRect): HTMLElement {
  const fly = tab.cloneNode(true) as HTMLElement
  for (const one of [fly, ...fly.querySelectorAll("*")])
    for (const name of ["role", "data-carries", "data-pane", "title"])
      one.removeAttribute(name)
  fly.setAttribute("aria-hidden", "true")
  fly.dataset.carried = ""
  delete fly.dataset.shown
  fly.className = cn(fly.className, CARRIED)
  fly.style.left = `${box.left}px`
  fly.style.top = `${box.top}px`
  fly.style.width = `${box.width}px`
  fly.style.translate = "0px 0px"
  document.body.append(fly)
  return fly
}

/** Where the tab lands, drawn now: its cell, or the place below. */
const landing = (card: HTMLElement, spot: TabSpot) =>
  card
    .querySelector(
      spot === "below" ? "[data-splits]" : "[data-tabs] > [data-cell]"
    )
    ?.getBoundingClientRect()

/** The copy flies to `to`, or back to `from`, and goes. */
function land(fly: HTMLElement, from: DOMRect, to: DOMRect = from) {
  fly.dataset.carried = "landing"
  fly.style.translate = `${to.left - from.left}px ${to.top - from.top}px`
  const gone = () => fly.remove()
  // With no motion the copy has no transition to end.
  if (parseFloat(getComputedStyle(fly).transitionDuration) === 0) return gone()
  fly.addEventListener("transitionend", (event) => {
    if (event.target === fly && event.propertyName === "translate") gone()
  })
  setTimeout(gone, 400)
}
