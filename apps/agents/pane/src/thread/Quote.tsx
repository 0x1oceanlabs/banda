import { useEffect, useRef, useState } from "react"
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

  if (!shown) return null
  return (
    // It floats as the chat's popups do (ADR 0058), a pill.
    <Button
      ref={button}
      variant="ghost"
      size="sm"
      className="absolute z-20 rounded-full bg-popover bg-clip-border text-popover-foreground shadow-float ring-1 ring-foreground/10 transition-colors hover:bg-accent dark:hover:bg-accent"
      style={{ left: shown.x, top: shown.y }}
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

type Selected = { text: string; x: number; y: number }

/** The text selected in one reply in `box`, and where under its end the
 * button goes, inside the box; none for any other selection. */
function selected(box: HTMLElement): Selected | undefined {
  const selection = window.getSelection()
  const text = selection?.toString().trim()
  if (!selection || !text) return undefined
  const range = selection.getRangeAt(0)
  const reply = replyOf(range.startContainer)
  if (!reply || reply !== replyOf(range.endContainer) || !box.contains(reply))
    return undefined
  const lines = range.getClientRects()
  const end = lines[lines.length - 1] ?? range.getBoundingClientRect()
  const bounds = box.getBoundingClientRect()
  if (end.bottom < bounds.top || end.top > bounds.bottom) return undefined
  const MARGIN = 8
  return {
    text,
    x: Math.max(
      MARGIN,
      Math.min(end.right - bounds.left - MARGIN, bounds.width - 96)
    ),
    y: Math.min(end.bottom - bounds.top + 4, bounds.height - 32),
  }
}

function replyOf(node: Node): Element | null | undefined {
  const element = node instanceof Element ? node : node.parentElement
  return element?.closest(`[${QUOTABLE}]`)
}
