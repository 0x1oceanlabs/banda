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
 * Near the end of a row that holds more than it shows, the row scrolls.
 */
import {
  type PointerEvent as ReactPointerEvent,
  type RefObject,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react"
import { edgeOf, nudge, pushed } from "@banda/ui/lib/edge-scroll"
import { cancelFrame, onMove } from "@banda/ui/lib/frames"
import { carried } from "@banda/ui/lib/lifted"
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
/** How far past the panel's sides it still holds a tab, and past a row it
 * still scrolls it, in pixels. */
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
 * room, as wide as that row's tabs are, which are all of one width there
 * (#5842).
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
  const room = from >= 0 ? width : (others[0]?.width ?? width)
  const closed = (one: TabBox) =>
    from >= 0 && one.left > row[from].left ? -(width + GAP) : 0
  const by = new Map(
    others.map((one, i) => [
      one.id,
      closed(one) + (at !== undefined && i >= at ? room + GAP : 0),
    ])
  )
  if (at === undefined) return { by }
  const before = others[at - 1]
  const first = row[0]?.left ?? 0
  const left = before
    ? before.left + closed(before) + before.width + GAP
    : first
  return { by, cell: { left, width: room } }
}

/** The panel's rows of tabs, as `data-tabs` says which. */
const rowsIn = (card: HTMLElement) => [
  ...card.querySelectorAll<HTMLElement>("[data-tabs]"),
]

/** The tabs of `row` that make room: each Pane's, by its entry, and the
 * details', by its own name (`details.ts`). */
const TABS = "[data-carries], [data-details]"
const tabsIn = (row: HTMLElement) => [
  ...row.querySelectorAll<HTMLElement>(`${TABS}, [data-last]`),
]
const tabOf = (id: string) =>
  `[data-carries="${CSS.escape(id)}"], [data-details="${CSS.escape(id)}"]`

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

  /** Lifts `entry`'s tab from a press on it, or on its Pane with the mod
   * held (#4415): whether it did, as a Pane that has no such tab does not. */
  const lift = useCallback(
    (event: ReactPointerEvent<HTMLElement>, entry: string): boolean => {
      const root = card.current
      const tab =
        event.currentTarget.closest<HTMLElement>(TABS) ??
        root?.querySelector<HTMLElement>(tabOf(entry))
      if (event.button !== 0 || event.pointerType === "touch") return false
      // A tab not drawn has no place to be lifted from.
      if (!tab || !root || tab.offsetWidth === 0) return false
      const rows = rowsIn(root)
      let held: Carry
      let off: { x: number; y: number }
      const spotAt = (x: number, y: number): TabSpot | undefined => {
        const panel = root.getBoundingClientRect()
        const tops = rows.map((row) => row.getBoundingClientRect())
        const first = tops[0]
        if (x < first.left - PAST || x > panel.right + PAST) return undefined
        if (held.splits && y > (first.bottom + panel.bottom) / 2) return "below"
        const tile = tops[1] && y >= tops[1].top ? 1 : 0
        const middle = x + off.x
        const within = middle - tops[tile].left + rows[tile].scrollLeft
        return { tile, at: placeIn(held.rows[tile], entry, within) }
      }
      let at: PointerEvent
      const place = () => {
        const spot = spotAt(at.clientX, at.clientY)
        if (!sameSpot(spot, held.spot)) setCarry((held = { ...held, spot }))
      }
      let frame = 0
      let scrolled: number[]
      /** Each move of the window's clock: a pointer held still near the
       * row's end scrolls it too, and the tab goes on along it. Never from
       * the Pane under the row, nor from a narrow row's middle. */
      const follow = () => {
        frame = onMove(follow)
        if (typeof held.spot !== "object") return
        const row = rows[held.spot.tile]
        const { left, width, top, bottom } = row.getBoundingClientRect()
        const { clientX: x, clientY: y } = at
        if (y < top - PAST || y > bottom + PAST) return
        const by = pushed(x, left, width, edgeOf(width))
        if (nudge(row, "scrollLeft", by)) place()
      }
      // From the press on: a quick one's first move is past the tab, which
      // would not hear it.
      event.currentTarget.setPointerCapture(event.pointerId)
      stop.current = carried(event, tab, event.currentTarget, {
        lifted: (middle) => {
          off = middle
          held = {
            entry,
            spot: undefined,
            rows: rows.map(boxesOf),
            splits: now.current.splits(entry),
          }
          setCarry(held)
          scrolled = rows.map((row) => row.scrollLeft)
          frame = onMove(follow)
        },
        over: (to) => {
          at = to
          place()
        },
        dropped: (kept) => {
          cancelFrame(frame)
          const to = kept ? held.spot : undefined
          const cell = to && landing(root, to)
          setCarry(undefined)
          if (to) now.current.onDrop(entry, to)
          // Put back, it flies to where it was lifted from.
          else rows.forEach((row, i) => (row.scrollLeft = scrolled[i]))
          return cell
        },
      })
      return true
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
    id: tab.dataset.carries ?? tab.dataset.details ?? tab.dataset.last!,
    left: tab.offsetLeft,
    width: tab.offsetWidth,
    ...(tab.dataset.last !== undefined && { last: true }),
  }))

/** Where the tab lands, drawn now: its cell, or the place below. */
const landing = (card: HTMLElement, spot: TabSpot) =>
  card
    .querySelector(
      spot === "below" ? "[data-splits]" : "[data-tabs] > [data-cell]"
    )
    ?.getBoundingClientRect()
