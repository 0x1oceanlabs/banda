import {
  type PointerEvent as ReactPointerEvent,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react"
import { slideOf } from "@banda/ui/lib/ease"
import { carried } from "@banda/ui/lib/lifted"
import { movedTo } from "@banda/ui/lib/order"
import { ownArc } from "@banda/ui/status"
import { inOrder, type Item } from "../model/flat"
import { placeAt } from "../model/place"
import { itemKey, type Row } from "../model/rows"
import { useDoing } from "./useActs"

/** The Arc of the line `item`, where it is the Person's own: another
 * member's is not theirs to place. */
const arcOf = (item: Item): Row | undefined =>
  item.kind === "piece" &&
  item.piece.kind === "arc" &&
  ownArc(item.piece.row.listed)
    ? item.piece.row
    : undefined

/** `items` with the Arc `key` the `at`th of its Person's. */
function withArcAt(items: readonly Item[], key: string, at: number): Item[] {
  const keys = items.filter(arcOf).map((item) => item.key)
  return keys.includes(key)
    ? inOrder(items, movedTo(keys, key, at))
    : [...items]
}

/**
 * An Arc's line dragged to its place among the Person's (ADR 0227,
 * decision 6): it lifts under the pointer as a tab does (`lifted.ts`), the
 * others step aside to leave its place, and let go it flies there and its
 * engine is asked to keep it. What the engine refuses, or a machine away,
 * puts it back, and its App says why. A finger scrolls the list instead.
 */
export function useArcDrag(items: readonly Item[]) {
  const list = useRef<HTMLDivElement>(null)
  const doing = useDoing()
  // Where the line stands meanwhile: in the hand, then dropped, until its
  // engine answered.
  const [moved, setMoved] = useState<{
    key: string
    at: number
    dropped?: true
  }>()
  const stop = useRef<() => void>(undefined)
  useEffect(() => () => stop.current?.(), [])
  const drawn = moved ? withArcAt(items, moved.key, moved.at) : items
  // As they are now, for a hand that holds one while another goes.
  const latest = useRef(items)
  useLayoutEffect(() => {
    latest.current = items
  }, [items])
  const arcsNow = () => latest.current.flatMap((item) => arcOf(item) ?? [])

  /** The lines of the Person's Arcs, as drawn. */
  const linesIn = (root: HTMLElement) => {
    const own = new Set(arcsNow().map(itemKey))
    return [...root.children].filter(
      (one): one is HTMLElement =>
        one instanceof HTMLElement && own.has(one.dataset.key ?? "")
    )
  }

  const press = (event: ReactPointerEvent) => {
    const root = list.current
    const line = (event.target as Element).closest<HTMLElement>(
      "button[data-arc]"
    )
    const key = line?.closest<HTMLElement>("[data-key]")?.dataset.key
    const from = arcsNow().findIndex((row) => itemKey(row) === key)
    if (!root || !line || !key || from < 0) return
    if (event.button !== 0 || event.pointerType === "touch") return
    let at = from
    let middle = 0
    stop.current = carried(event.nativeEvent, line, root, {
      lifted: ({ y }) => {
        middle = y
        setMoved({ key, at })
      },
      over: (to) => {
        // By where each stands in the list, whatever slides there now.
        const top = root.getBoundingClientRect().top - root.offsetTop
        const next = linesIn(root).filter(
          (one) =>
            one.dataset.key !== key &&
            top + one.offsetTop + one.offsetHeight / 2 < to.clientY + middle
        ).length
        if (next === at) return
        at = next
        setMoved({ key, at })
      },
      dropped: (kept) => {
        const rows = arcsNow()
        const was = rows.findIndex((row) => itemKey(row) === key)
        const row = rows[was]
        if (!kept || !row || at === was) {
          setMoved(undefined)
          return undefined
        }
        const others = rows.filter((one) => one !== row)
        const place = placeAt(row, others, at, Date.now())
        const own = { key, at, dropped: true as const }
        setMoved(own)
        doing(row, "place", { place }, () =>
          setMoved((now) => (now === own ? undefined : now))
        )
        return linesIn(root)
          .find((one) => one.dataset.key === key)
          ?.getBoundingClientRect()
      },
    })
  }

  // The others slide to where they stand now, while one is in the hand
  // and as it is let go.
  const tops = useRef(new Map<string, number>())
  const slides = useRef(false)
  useLayoutEffect(() => {
    const root = list.current
    const were = tops.current
    const sliding = moved !== undefined || slides.current
    slides.current = moved !== undefined
    tops.current = new Map()
    if (!root || !sliding) return
    for (const one of linesIn(root)) {
      const key = one.dataset.key!
      const now = one.offsetTop
      const was = were.get(key)
      tops.current.set(key, now)
      if (was === undefined || was === now || key === moved?.key) continue
      const how = slideOf(one)
      if (how)
        one.animate(
          [{ transform: `translateY(${was - now}px)` }, { transform: "none" }],
          how
        )
    }
  })

  return {
    list,
    /** What the list draws, the line in the hand where it would stand. */
    items: drawn,
    /** The line in the hand, by its key. */
    held: moved && !moved.dropped ? moved.key : undefined,
    press,
  }
}
