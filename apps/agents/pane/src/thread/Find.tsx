import { useEffect, useRef, useState, useSyncExternalStore } from "react"
import { FindBar, type Found, round } from "@banda/ui/components/find-bar"
import { useRevealMatch } from "../entries/parts/clamp"

/** Find in the Thread's messages, from its shortcut or a selection in
 * its menu. The bar takes the focus itself the first time it opens. */
export function useThreadFind(
  area: React.RefObject<HTMLElement | null>,
  version: unknown,
  resume: (from: HTMLElement) => void
) {
  const [find, setFind] = useState<{
    query: string
    at: number
    from?: Element | null
  }>()
  const field = useRef<HTMLInputElement>(null)
  const query = find?.query ?? ""
  const found = useFound(area, query, find?.at ?? 0, version)
  return {
    query,
    open: (words?: string) => {
      const from = document.activeElement
      if (words !== undefined) setFind({ query: words, at: 0 })
      else setFind((now) => now ?? { query: "", at: 0, from })
      field.current?.select()
    },
    bar: find && (
      <FindBar
        field={field}
        query={query}
        found={found}
        onQuery={(query) => setFind({ ...find, query, at: 0 })}
        onStep={(by) => setFind({ ...find, at: found.current + by })}
        onClose={() => {
          setFind(undefined)
          if (find.from instanceof HTMLElement) resume(find.from)
        }}
        label="Find in thread"
      />
    ),
  }
}

/** The names the window's CSS marks found words by. */
const FOUND = "find"
const CURRENT = "find-current"

/** Adjacent words of one paragraph can have different markup. Anything
 * else (a button, a break, a new message) ends the stretch on both sides. */
const INLINE = "a,b,code,del,em,i,kbd,mark,s,samp,small,span,strong,sub,sup,u"

/** Where `query` shows as text under `root`, in any case, in order. */
function rangesOf(root: HTMLElement, query: string): Range[] {
  const ranges: Range[] = []
  // A literal match in the original text keeps DOM offsets even where
  // changing case changes the number of characters.
  const word = new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu")
  const parts: { node: Text; start: number }[] = []
  let text = ""
  const flush = () => {
    if (!text) return
    // Matches never overlap. Walk the text nodes just once, in order.
    let i = 0
    const partAt = (at: number) => {
      while (i + 1 < parts.length && parts[i + 1].start <= at) i++
      return parts[i]
    }
    for (const match of text.matchAll(word)) {
      const after = match.index + match[0].length
      const first = partAt(match.index)
      const last = partAt(after - 1)
      const range = document.createRange()
      range.setStart(first.node, match.index - first.start)
      range.setEnd(last.node, after - last.start)
      ranges.push(range)
    }
    parts.length = 0
    text = ""
  }
  const visit = (node: Node) => {
    if (node instanceof Text) {
      if (node.length) {
        parts.push({ node, start: text.length })
        text += node.data
      }
      return
    }
    if (!(node instanceof Element)) return
    if (node.matches(".sr-only, [data-find-skip]")) return flush()
    const block = !node.matches(INLINE)
    if (block) flush()
    for (const child of node.childNodes) visit(child)
    if (block) flush()
  }
  visit(root)
  flush()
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

/** The page's highlight `name`: one for every Thread's words, as the CSS
 * names it once. */
function highlight(name: string): Highlight {
  const kept = CSS.highlights.get(name) ?? new Highlight()
  CSS.highlights.set(name, kept)
  return kept
}

/** Marks what one Thread's Find found, beside another's; what takes just
 * that off again. */
function mark(found: Range[], current?: Range): () => void {
  const all = highlight(FOUND)
  // Named after the other, so it shows over it.
  const now = highlight(CURRENT)
  for (const range of found) all.add(range)
  if (current) now.add(current)
  return () => {
    for (const range of found) all.delete(range)
    if (current) now.delete(current)
  }
}

/** While the Person is in Find, its highlighted words in `view` are their
 * place. */
export function focusedMatch(view: HTMLElement) {
  if (!document.activeElement?.closest("[data-find-skip]")) return
  for (const hit of CSS.highlights.get(CURRENT) ?? [])
    if (hit instanceof Range && view.contains(hit.startContainer)) return hit
}

/**
 * Marks where `query` shows under `root`, the `at`th of them, counted
 * round, as the one found now, which it scrolls to. Marked again as the
 * Thread changes (`version`), once a frame at most.
 */
function useFound(
  root: React.RefObject<HTMLElement | null>,
  query: string,
  at: number,
  version: unknown
): Found {
  // How many it found comes from the page, not from React: a store it
  // keeps.
  const [counted] = useState(countStore)
  const shown = useRef<string>(undefined)
  const unmark = useRef<() => void>(undefined)
  const show = useRevealMatch()
  useEffect(() => {
    const element = root.current
    if (!element || !query) {
      counted.set(0)
      shown.current = undefined
      show()
      return unmark.current?.()
    }
    // It scrolls when the Person looks for something new, not as the
    // Thread grows.
    const looking = `${query}\n${at}`
    const fresh = shown.current !== looking
    const look = () => {
      const ranges = rangesOf(element, query)
      counted.set(ranges.length)
      shown.current = looking
      const current = ranges.at(round(at, ranges.length))
      unmark.current?.()
      unmark.current = mark(ranges, current)
      show(current)
      if (fresh && current) reveal(element, current)
    }
    const frame = requestAnimationFrame(look)
    // And once what it opened stands at its height.
    const opened = fresh ? setTimeout(look, OPENED_AFTER) : undefined
    return () => {
      cancelAnimationFrame(frame)
      clearTimeout(opened)
    }
  }, [counted, root, query, at, version, show])
  useEffect(() => () => unmark.current?.(), [])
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
