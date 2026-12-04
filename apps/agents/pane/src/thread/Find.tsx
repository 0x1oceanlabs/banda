import { useEffect, useRef, useState, useSyncExternalStore } from "react"
import type { Found } from "@banda/ui/components/find-bar"

/** The names the window's CSS marks found words by. */
const FOUND = "find"
const CURRENT = "find-current"

/** The `at`th of `count`, counted round either way. */
function round(at: number, count: number): number {
  return count === 0 ? 0 : ((at % count) + count) % count
}

/** Where `query` shows as text under `root`, in any case, in order. Words
 * only a screen reader hears, and the find bar's own, are not found. */
function rangesOf(root: HTMLElement, query: string): Range[] {
  const wanted = query.toLocaleLowerCase()
  const ranges: Range[] = []
  const walker = document.createTreeWalker(
    root,
    NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT,
    {
      acceptNode: (node) =>
        node instanceof Element && node.matches(".sr-only, [data-find-skip]")
          ? NodeFilter.FILTER_REJECT
          : NodeFilter.FILTER_ACCEPT,
    }
  )
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node.nodeType !== Node.TEXT_NODE) continue
    const text = node.textContent?.toLocaleLowerCase() ?? ""
    for (
      let at = text.indexOf(wanted);
      at >= 0;
      at = text.indexOf(wanted, at + wanted.length)
    ) {
      const range = document.createRange()
      range.setStart(node, at)
      range.setEnd(node, at + wanted.length)
      ranges.push(range)
    }
  }
  return ranges
}

/** Scrolls the scroller around `range` so it shows, a third down. */
function reveal(root: HTMLElement, range: Range) {
  const view = root.querySelector<HTMLElement>(
    "[data-slot=message-scroller-viewport]"
  )
  if (!view) return
  const box = view.getBoundingClientRect()
  const found = range.getBoundingClientRect()
  if (found.top >= box.top && found.bottom <= box.bottom) return
  view.scrollTo({ top: view.scrollTop + found.top - box.top - box.height / 3 })
}

function unmark() {
  CSS.highlights.delete(FOUND)
  CSS.highlights.delete(CURRENT)
}

/**
 * Marks where `query` shows under `root`, the `at`th of them, counted
 * round, as the one found now, which it scrolls to. Marked again as the
 * Thread changes (`version`), once a frame at most.
 */
export function useFound(
  root: React.RefObject<HTMLElement | null>,
  query: string,
  at: number,
  version: unknown
): Found {
  // How many it found comes from the page, not from React: a store it
  // keeps.
  const [counted] = useState(countStore)
  const shown = useRef<string>(undefined)
  useEffect(() => {
    const element = root.current
    if (!element || !query) {
      counted.set(0)
      shown.current = undefined
      return unmark()
    }
    const frame = requestAnimationFrame(() => {
      const ranges = rangesOf(element, query)
      counted.set(ranges.length)
      CSS.highlights.set(FOUND, new Highlight(...ranges))
      if (ranges.length === 0) return CSS.highlights.delete(CURRENT)
      const current = ranges[round(at, ranges.length)]
      CSS.highlights.set(CURRENT, new Highlight(current))
      // It scrolls when the Person looks for something new, not as the
      // Thread grows.
      const looking = `${query}\n${at}`
      if (shown.current !== looking) reveal(element, current)
      shown.current = looking
    })
    return () => cancelAnimationFrame(frame)
  }, [counted, root, query, at, version])
  useEffect(() => unmark, [])
  const count = useSyncExternalStore(counted.listen, counted.get)
  return { count, current: round(at, count) }
}

function countStore() {
  let count = 0
  const heard = new Set<() => void>()
  return {
    get: () => count,
    set: (next: number) => {
      if (next === count) return
      count = next
      heard.forEach((hear) => hear())
    },
    listen: (hear: () => void) => {
      heard.add(hear)
      return () => void heard.delete(hear)
    },
  }
}
