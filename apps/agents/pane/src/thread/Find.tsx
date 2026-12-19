import { useEffect, useRef, useState, useSyncExternalStore } from "react"
import { type Found, round } from "@banda/ui/components/find-bar"

/** The names the window's CSS marks found words by. */
const FOUND = "find"
const CURRENT = "find-current"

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

/** The `overflow` of a box the Person can scroll. */
const SCROLLS = new Set(["auto", "scroll"])

/** How long an entry takes to open, and a little more: what Find opened
 * is shown again once it has its height. */
const OPENED_AFTER = 260

/** Scrolls the scroller around `range` so it shows, a third down. */
function reveal(root: HTMLElement, range: Range) {
  const view = root.querySelector<HTMLElement>(
    "[data-slot=message-scroller-viewport]"
  )
  if (!view) return
  // Inside a box that scrolls by itself, as what a command printed, the
  // box shows it first.
  for (
    let box = range.startContainer.parentElement;
    box && box !== view;
    box = box.parentElement
  ) {
    // Never one that only cuts what it holds, as a long message's.
    const { overflowX, overflowY } = getComputedStyle(box)
    const around = box.getBoundingClientRect()
    const found = range.getBoundingClientRect()
    if (
      SCROLLS.has(overflowY) &&
      (found.top < around.top || found.bottom > around.bottom)
    )
      box.scrollTop += found.top - around.top - around.height / 3
    if (
      SCROLLS.has(overflowX) &&
      (found.left < around.left || found.right > around.right)
    )
      box.scrollLeft += found.left - around.left - around.width / 3
  }
  const box = view.getBoundingClientRect()
  const found = range.getBoundingClientRect()
  if (found.top >= box.top && found.bottom <= box.bottom) return
  view.scrollTo({ top: view.scrollTop + found.top - box.top - box.height / 3 })
}

function unmark() {
  CSS.highlights.delete(FOUND)
  CSS.highlights.delete(CURRENT)
}

/** While the Person is in Find, its highlighted words are their place. */
export function focusedMatch() {
  if (!document.activeElement?.closest("[data-find-skip]")) return
  const hit = CSS.highlights.get(CURRENT)?.values().next().value
  if (hit instanceof Range) return hit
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
    // It scrolls when the Person looks for something new, not as the
    // Thread grows.
    const looking = `${query}\n${at}`
    const fresh = shown.current !== looking
    const mark = () => {
      const ranges = rangesOf(element, query)
      counted.set(ranges.length)
      CSS.highlights.set(FOUND, new Highlight(...ranges))
      shown.current = looking
      if (ranges.length === 0) return CSS.highlights.delete(CURRENT)
      const current = ranges[round(at, ranges.length)]
      CSS.highlights.set(CURRENT, new Highlight(current))
      if (fresh) reveal(element, current)
    }
    const frame = requestAnimationFrame(mark)
    // And once what it opened stands at its height.
    const opened = fresh ? setTimeout(mark, OPENED_AFTER) : undefined
    return () => {
      cancelAnimationFrame(frame)
      clearTimeout(opened)
    }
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
