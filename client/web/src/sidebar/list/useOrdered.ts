import {
  type KeyboardEvent,
  type PointerEvent,
  type UIEvent,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type WheelEvent,
} from "react"
import type { ProjectSummary } from "@banda/contract"
import { type SidebarInput, sidebarOf } from "../model/drawn"
import type { Item } from "../model/flat"
import type { Settings } from "../model/settings"
import { type Held, letIn, stillOf } from "../model/still"
import { useSources } from "../sources"
import type { Opened } from "../model/panes"

/** How long no card shows its actions by the pointer after a wheel, a
 * scroll or a key that moves in the list, in ms (spec S7a): a card that
 * comes under a still pointer is not one it went to. */
const CALM = 300

/** The list held as `items` draw it, with nothing come since. */
const heldAs = (items: readonly Item[]): Held => ({ items, came: new Set() })

/** Where the pointer is over the list, in the window's px. */
type Hand = { list: Element; y: number }

/** Whether the pointer is above the lower edge of the row of `key`, or
 * with none above the first row, so what comes in there moves nothing at
 * the pointer or above it. */
function edgeBelow({ list, y }: Hand, key: string | undefined): boolean {
  const row = list.querySelector(
    key === undefined ? "[data-key]" : `[data-key="${CSS.escape(key)}"]`
  )
  if (!row) return false
  const { top, bottom } = row.getBoundingClientRect()
  return y < (key === undefined ? top : bottom)
}

/** The keys that move in the list, by their codes. */
const MOVING_KEYS: ReadonlySet<string> = new Set([
  "ArrowUp",
  "ArrowDown",
  "Home",
  "End",
  "PageUp",
  "PageDown",
])

/**
 * What the sidebar draws (`sidebarOf`) of what the Window's stores hold:
 * what every module lists, read by the Later clock; the other machines
 * the order places; and this machine's Projects that wait for the Person,
 * but those whose trust they put off on this device; as `settings` and
 * `view` have it. The bar's counts read it as the list does.
 */
export function useDrawn(
  projects: readonly ProjectSummary[],
  settings: SidebarInput["settings"],
  { tab, more, folded, someday, sections }: SidebarInput["view"],
  /** The open Panes, where they are listed too: the list at the Window's
   * left lists them, the counts and the small inbox do not. */
  opened?: Opened
) {
  // What every module lists; the Later clock, by which each Thread's
  // standing is read (ADR 0074); the other machines of `hosts.toml` the
  // order places, as Alt+U places them (ADR 0081).
  const { lists, now, elsewhere } = useSources()
  const drawn = useMemo(
    () =>
      sidebarOf({
        lists,
        now,
        projects,
        elsewhere,
        settings,
        ...(opened ? { open: opened.open } : {}),
        ...(opened?.task ? { focus: opened.task } : {}),
        view: { tab, more, folded, someday, sections },
      }),
    [
      lists,
      now,
      projects,
      elsewhere,
      settings,
      opened,
      tab,
      more,
      folded,
      someday,
      sections,
    ]
  )
  return { drawn, lists, now }
}

/**
 * The sidebar list as it is drawn (`useDrawn`), as the Person has it in
 * view: the tab, a cut list whole (`more`), the groups folded, and when
 * inbox zero last told of Someday. It is drawn as it is, but for one rule
 * (ADR 0098, decision 6; `still.ts`): while the pointer is over the list,
 * its order stays as it was drawn, so no card runs out from under a
 * click, and a new one comes below the pointer or waits. Another view by the Person's hand is drawn at once, under the
 * pointer too. `list` goes on the list's scroller, or on what holds it and
 * what stands over it (`Sections.tsx`), which is calm for a moment after a
 * wheel, a scroll or a key that moves in it; `now` is the Later clock its
 * words read.
 */
export function useOrdered(
  projects: readonly ProjectSummary[],
  settings: Settings,
  view: SidebarInput["view"],
  opened?: Opened
) {
  const { tab, more, folded } = view
  const { drawn: fresh, now } = useDrawn(projects, settings, view, opened)
  // The list as it was drawn when the pointer came over it; none while
  // the pointer is elsewhere.
  const [under, setUnder] = useState<Held>()
  // Another view, by the Person's hand, draws its order straight away.
  const [scene, setScene] = useState({ tab, more, folded, settings })
  if (
    scene.tab !== tab ||
    scene.more !== more ||
    scene.folded !== folded ||
    scene.settings !== settings
  ) {
    setScene({ tab, more, folded, settings })
    if (under) setUnder(heldAs(fresh.items))
  }
  // The window blurred or hidden lets go, so the order never sticks; the
  // pointer that moves over the list again keeps it again.
  useEffect(() => {
    const away = () => setUnder(undefined)
    const hidden = () => document.hidden && away()
    // The pointer out of the window makes no next move to let go by.
    const page = document.documentElement
    addEventListener("blur", away)
    page.addEventListener("pointerleave", away)
    document.addEventListener("visibilitychange", hidden)
    return () => {
      removeEventListener("blur", away)
      page.removeEventListener("pointerleave", away)
      document.removeEventListener("visibilitychange", hidden)
    }
  }, [])
  // A row that went from under the pointer takes its leave with it: the
  // next move that is not over the list says it (#5770). React's handler
  // runs first, and knows the list's own menus, drawn elsewhere, as its.
  const moved = useRef<Event>(undefined)
  const holds = under !== undefined
  useEffect(() => {
    if (!holds) return
    const elsewhere = (event: Event) => {
      if (event !== moved.current) setUnder(undefined)
    }
    addEventListener("pointermove", elsewhere)
    return () => removeEventListener("pointermove", elsewhere)
  }, [holds])
  const items = useMemo(
    () => (under ? stillOf(under.items, fresh.items) : fresh.items),
    [under, fresh]
  )
  // A new card comes in under the hand too, where the rows it pushes down
  // are all below the pointer (`letIn`): measured before it is painted.
  const hand = useRef<Hand>(undefined)
  useLayoutEffect(() => {
    const at = hand.current
    if (!under || !at) return
    const held = { items, came: under.came }
    const said = new Map<string | undefined, boolean>()
    const below = (key: string | undefined) => {
      const known = said.get(key) ?? edgeBelow(at, key)
      said.set(key, known)
      return known
    }
    const next = letIn(held, fresh.items, below)
    if (next !== held) setUnder(next)
  }, [under, items, fresh])
  // After a wheel, a scroll or a key that moves in it, the list is calm
  // for a moment (spec S7a). Its attribute alone says so, to the CSS, and
  // nothing is drawn again.
  const calm = useRef<ReturnType<typeof setTimeout>>(undefined)
  useEffect(() => () => clearTimeout(calm.current), [])
  const settle = (list: Element) => {
    list.setAttribute("data-calm", "")
    clearTimeout(calm.current)
    calm.current = setTimeout(() => list.removeAttribute("data-calm"), CALM)
  }
  const over = (event: PointerEvent) => {
    const list = event.currentTarget
    // Over a menu of a card, drawn elsewhere, where the hand is says
    // nothing of the rows.
    hand.current = list.contains(event.target as Node)
      ? { list, y: event.clientY }
      : undefined
    if (!under) setUnder(heldAs(items))
  }
  return {
    ordered: { ...fresh, items },
    now,
    /** What the list's scroller, or what holds it, listens to. */
    list: {
      "data-sidebar-list": "",
      onPointerEnter: over,
      onPointerMove: (event: PointerEvent) => {
        moved.current = event.nativeEvent
        over(event)
      },
      onPointerLeave: () => setUnder(undefined),
      onWheel: (event: WheelEvent) => settle(event.currentTarget),
      onScrollCapture: (event: UIEvent) => settle(event.currentTarget),
      onKeyDownCapture: (event: KeyboardEvent) => {
        if (MOVING_KEYS.has(event.code)) settle(event.currentTarget)
      },
    },
  }
}
