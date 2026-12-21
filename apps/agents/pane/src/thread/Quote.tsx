import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { Button } from "@banda/ui/components/button"
import { rangeMarkdown } from "@banda/ui/lib/markdown-copy"
import { tileOf } from "@banda/ui/lib/tile"
import { QuoteIcon } from "lucide-react"

/** Where a reply's text is that can be quoted, one reply each: the
 * Agent's messages mark theirs. */
const QUOTABLE = "data-quotable"

/**
 * A button by the text a Person selected in one of the Agent's replies,
 * which quotes it in the composer, as T3 Code's Cite does (ADR 0015,
 * decision 6): as Markdown, as a copy of it is, so its code, links and
 * lists stay. It shows once the selection is made, not while the mouse
 * drags it, and goes with it.
 */
export function QuoteSelection({
  area,
  onQuote,
}: {
  /** The box the transcript scrolls in, which the button is placed in. */
  area: React.RefObject<HTMLElement | null>
  onQuote: (text: string) => void
}) {
  const [shown, setShown] = useState<Selected>()
  const button = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    const box = area.current
    if (!box) return
    let pressing = false
    // Once a frame at most, as a selection and a scroll change often.
    let frame = 0
    const look = () => {
      if (pressing) return
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(() => setShown(selected(box)))
    }
    const press = (event: PointerEvent) => {
      if (button.current?.contains(event.target as Node)) return
      cancelAnimationFrame(frame)
      pressing = true
      setShown(undefined)
    }
    const release = () => {
      if (!pressing) return
      pressing = false
      look()
    }
    // A Pane can narrow and wrap the selection without a scroll.
    const stop = tileOf(box).watch(() => {
      if (button.current) look()
    })
    document.addEventListener("selectionchange", look)
    box.addEventListener("pointerdown", press)
    document.addEventListener("pointerup", release)
    box.addEventListener("scroll", look, true)
    return () => {
      cancelAnimationFrame(frame)
      stop()
      document.removeEventListener("selectionchange", look)
      box.removeEventListener("pointerdown", press)
      document.removeEventListener("pointerup", release)
      box.removeEventListener("scroll", look, true)
    }
  }, [area])

  // Measure the actual pill before paint. Its type and padding follow the
  // theme, independently of the zoom on the reply.
  useLayoutEffect(() => {
    if (shown && button.current) place(button.current, shown)
  }, [shown])

  if (!shown) return null
  return (
    // It floats as the chat's popups do (ADR 0058), a pill.
    <Button
      ref={button}
      variant="ghost"
      size="sm"
      className="absolute z-20 rounded-full bg-popover bg-clip-border text-popover-foreground shadow-float ring-1 ring-foreground/10 transition-colors hover:bg-accent dark:hover:bg-accent"
      // The selection stays while the button is pressed.
      onPointerDown={(event) => event.preventDefault()}
      onClick={() => {
        const selection = window.getSelection()
        const box = area.current
        const quote =
          selection?.rangeCount && box
            ? quoteOf(selection.getRangeAt(0), box)
            : null
        // Let go of the reply's selection before the composer takes its own.
        selection?.removeAllRanges()
        setShown(undefined)
        onQuote(quote ?? shown.text)
      }}
    >
      <QuoteIcon />
      Quote
    </Button>
  )
}

/**
 * What `range` selects in one reply in `within`, as the Markdown a quote
 * of it is; none for a selection over more than one reply, or one whose
 * plain words are right, as within one text.
 */
export function quoteOf(range: Range, within: Element): string | null {
  const reply = replyOf(range.startContainer)
  if (!reply || reply !== replyOf(range.endContainer)) return null
  const copied = rangeMarkdown(range, within)
  return copied && unescaped(copied.text)
}

/** A sign Markdown's writer puts a backslash before, for a reader that
 * would take it as a mark; the composer takes both as text. */
const ESCAPED = /\\([\\`*_{}[\]()<>#+\-.!~$|&:])/g
/** A run of code in a line: its ticks, and what is between them. */
const CODE = /(`+)[^`]*?\1/g

/** `markdown` as the composer reads it: no backslash before a sign,
 * but in code, whose backslashes are its own. */
export function unescaped(markdown: string): string {
  let fenced: string | undefined
  return markdown
    .split("\n")
    .map((line) => {
      const fence = /^\s*(```+|~~~+)/.exec(line)?.[1]
      if (fenced !== undefined) {
        if (fence?.startsWith(fenced)) fenced = undefined
        return line
      }
      if (fence) {
        fenced = fence
        return line
      }
      let out = ""
      let at = 0
      for (const code of line.matchAll(CODE)) {
        out += line.slice(at, code.index).replace(ESCAPED, "$1") + code[0]
        at = code.index + code[0].length
      }
      return out + line.slice(at).replace(ESCAPED, "$1")
    })
    .join("\n")
}

type Selected = {
  text: string
  bounds: DOMRect
  selection: DOMRect
  column: DOMRect
  end: DOMRect
  backward: boolean
  right: number
}

/** The space after a paragraph's last words is free. Never take space
 * from the rest of a sentence, another table cell or a code block. */
function roomAfter(range: Range): number {
  const node = range.endContainer
  const block = (node instanceof Element ? node : node.parentElement)?.closest(
    "p, h1, h2, h3, h4, h5, h6"
  )
  if (!block) return 0
  const tail = range.cloneRange()
  tail.collapse(false)
  tail.setEnd(block, block.childNodes.length)
  if (Array.from(tail.getClientRects()).some((rect) => rect.width > 0)) return 0
  return block.getBoundingClientRect().right
}

/** A selection inside one reply, while its end is still in view. */
function selected(box: HTMLElement): Selected | undefined {
  const selection = window.getSelection()
  const text = selection?.toString().trim()
  if (!selection || !text) return undefined
  const range = selection.getRangeAt(0)
  const reply = replyOf(range.startContainer)
  if (!reply || reply !== replyOf(range.endContainer) || !box.contains(reply))
    return undefined
  // A Range is always in document order. Follow the end the Person moved.
  const backward = selection.direction === "backward"
  const lines = range.getClientRects()
  const end = lines[backward ? 0 : lines.length - 1]
  const bounds = box.getBoundingClientRect()
  if (!end || end.bottom < bounds.top || end.top > bounds.bottom)
    return undefined
  return {
    text,
    bounds,
    selection: range.getBoundingClientRect(),
    column: reply.getBoundingClientRect(),
    end,
    backward,
    right: backward ? 0 : roomAfter(range),
  }
}

/** Keep Quote near the release point. Drop below the line when words
 * follow, without moving back to the middle of a long selection. */
function place(
  button: HTMLElement,
  { bounds, selection, column, end, backward, right }: Selected
) {
  const { width, height } = button.getBoundingClientRect()
  const gap = 8
  const beside = backward ? end.left - gap - width : end.right + gap
  // Stay below the preceding line even when the pill is taller than text.
  const centre = (end.top + end.bottom - height) / 2
  const line = selection.top < end.top ? Math.max(end.top, centre) : centre
  const fits =
    !backward &&
    beside + width <= Math.min(right, bounds.right - gap) &&
    line >= bounds.top + gap &&
    line + height <= bounds.bottom - gap
  const below = end.bottom + gap / 2
  const above = end.top - gap / 2 - height
  // With a backwards drag across lines the next line is selected too.
  const preferAbove =
    (backward && selection.bottom > end.bottom) ||
    below + height > bounds.bottom - gap
  const y = fits
    ? line
    : preferAbove && above >= bounds.top + gap
      ? above
      : below
  const top = Math.max(
    bounds.top + gap,
    Math.min(y, bounds.bottom - height - gap)
  )
  const limit = Math.min(column.right, bounds.right - gap) - width
  let left = Math.max(
    bounds.left + gap,
    Math.min(Math.max(column.left, beside), limit)
  )
  // Above the first line the work summary can be in the way. Leave its
  // button clickable when there is space next to it in the same column.
  if (!fits) {
    const other = document
      .elementsFromPoint(left, top + height / 2)
      .find((el) => el !== button && el instanceof HTMLButtonElement)
    if (other) {
      const after = other.getBoundingClientRect().right + gap
      if (after <= limit) left = after
    }
  }
  button.style.left = left - bounds.left + "px"
  button.style.top = top - bounds.top + "px"
}

function replyOf(node: Node): Element | null | undefined {
  const element = node instanceof Element ? node : node.parentElement
  return element?.closest(`[${QUOTABLE}]`)
}
