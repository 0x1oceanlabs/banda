import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useLayoutEffect,
  useRef,
  useState,
} from "react"
import { flushSync } from "react-dom"
import { watchWidth } from "../hooks/use-wider-than"
import { tableCopied } from "../lib/markdown-copy"
import { numericColumns } from "../lib/number-columns"
import { Button } from "./button"
import { CopyButton } from "./copy-button"
import { BLOCK_ACT, LookButtons } from "./look-buttons"
import { stopFollowing } from "./message-scroller"

/** The rows a reply's table shows before "Show all" (ADR 0193, decision
 * 5). */
export const TABLE_ROWS = 10

/** The letters a cell holds on one line; a longer one may wrap, in a column
 * about as wide as these (`globals.css`), so two fit a phone's width. */
const SHORT = 12
/** The letters of the longest word that makes its column wider; a longer
 * one, as a path, breaks. */
const LONG_WORD = /\S{25}/

/** Whether a word of `cell` is too long for a column. Each text by itself:
 * a line break in a cell leaves no space in its words. */
function breaks(cell: HTMLElement): boolean {
  const texts = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT)
  while (texts.nextNode())
    if (LONG_WORD.test(texts.currentNode.nodeValue ?? "")) return true
  return false
}

/** Says of each cell what the stylesheet lays it out by: whether it stays
 * on one line, whether a word of it may break, and whether its column is of
 * numbers, unless the Markdown aligned it; and of each row whether it is the
 * tenth or past it. Gives how many rows its body has. On the page and not in
 * React: Streamdown keeps the rows that did not change, and a later row may
 * change what its column is. */
function markCells(table: HTMLTableElement): number {
  const rows = [...table.rows].map((row) => [...row.cells])
  const words = rows.map((row) =>
    row.map((cell) => cell.textContent?.trim() ?? "")
  )
  const numbers = numericColumns(words)
  rows.forEach((row, at) =>
    row.forEach((cell, column) => {
      const aligned = cell.style.textAlign || cell.hasAttribute("align")
      const { length } = words[at][column]
      const number = numbers[column] && cell.tagName === "TD"
      cell.toggleAttribute("data-short", number || length <= SHORT)
      cell.toggleAttribute("data-breaks", length > SHORT && breaks(cell))
      cell.toggleAttribute("data-number", numbers[column] && !aligned)
    })
  )
  const body = [...table.rows].filter((row) => row.parentNode !== table.tHead)
  body.forEach((row, at) => {
    row.toggleAttribute("data-tenth", at === TABLE_ROWS - 1)
    row.toggleAttribute("data-past", at >= TABLE_ROWS)
  })
  return body.length
}

/** How the host looks at a reply's `nth` table whole (ADR 0193, decision
 * 2): in Quick Look, or with `keep` as a Pane beside. None where it gives
 * no way, as in a file's Markdown. */
export type ShowTable = (nth: number, keep?: boolean) => void
const Shows = createContext<ShowTable | null>(null)

/** The host's way to look at the tables of the Markdown inside. */
export function MarkdownTables({
  show,
  children,
}: {
  show: ShowTable
  children: ReactNode
}) {
  return <Shows value={show}>{children}</Shows>
}

/** Says which cells of the first row stand under `acts`, as the table is
 * scrolled now: they fade whole while those show. */
function markCovered(table: HTMLTableElement, acts: HTMLElement): void {
  const over = acts.getBoundingClientRect()
  const name = document.createRange()
  const covered = [...(table.rows[0]?.cells ?? [])].map((cell) => {
    name.selectNodeContents(cell)
    const { left, right } = name.getBoundingClientRect()
    return [cell, left < over.right && right > over.left] as const
  })
  for (const [cell, is] of covered) cell.toggleAttribute("data-covered", is)
}

/**
 * A table a reply writes, in the Thread (ADR 0193, decisions 2 and 5;
 * #5915): its words wrap to the talk's width, and only one of many columns
 * scrolls, sideways, fading where more follow. Its buttons stand in its
 * top right corner. Of a longer one ten rows show, and "Show all" under it
 * shows the rest in place.
 */
export function MarkdownTable({ children }: { children?: ReactNode }) {
  const table = useRef<HTMLTableElement>(null)
  const acts = useRef<HTMLDivElement>(null)
  const [rows, setRows] = useState(0)
  const [all, setAll] = useState(false)
  // Asked as the buttons come, and as the table moves under them; with none
  // in sight it measures nothing.
  const cover = useCallback(() => {
    const over = acts.current
    const show = over?.parentElement?.matches(":hover, :focus-within")
    if (show && table.current) markCovered(table.current, over!)
  }, [])
  // Read as drawn, and again as its words change: a reply that streams
  // grows its table, and a link to a file gains its name once it is found.
  useLayoutEffect(() => {
    const drawn = table.current
    if (!drawn) return
    const read = () => {
      setRows(markCells(drawn))
      cover()
    }
    read()
    const watch = new MutationObserver(read)
    watch.observe(drawn, {
      childList: true,
      characterData: true,
      subtree: true,
    })
    const unwatch = watchWidth(drawn.parentElement!, cover)
    return () => {
      watch.disconnect()
      unwatch()
    }
  }, [cover])
  const long = rows > TABLE_ROWS
  // A note's table is looked at in place: notes are drawn last, out of
  // the order they are written in.
  const host = useContext(Shows)
  const [inNote, setInNote] = useState(false)
  useLayoutEffect(() => {
    setInNote(!!table.current?.closest("section[data-footnotes]"))
  }, [])
  const shows = inNote ? null : host
  // Which of its reply's body tables it is, in the order the page draws
  // them (`tableOf` finds it again by that).
  const nth = () => {
    const drawn = table.current
    const all = drawn?.closest('[data-slot="markdown"]')
    const body = [...(all?.querySelectorAll("table") ?? [])].filter(
      (one) => !one.closest("section[data-footnotes]")
    )
    return drawn ? body.indexOf(drawn) : -1
  }
  const open = (keep?: boolean) => {
    const at = nth()
    if (at >= 0) shows?.(at, keep)
  }
  // The rest opens downward, as a folded message does. Folded back, the
  // button stays in sight, however long the table was.
  const flip = (button: HTMLElement) => {
    stopFollowing(button, all)
    flushSync(() => setAll(!all))
    if (all)
      button.scrollIntoView({
        block: "nearest",
        // Chromium's: only what scrolls the words, never the Strip.
        container: "nearest",
      } as ScrollIntoViewOptions)
  }
  return (
    // 12 px to the words round it; its acts stand in its top right corner,
    // over its head's cells, quiet until the table is under the pointer, as
    // a code block's (#5716); a column's name under them fades meanwhile. A
    // finger has no pointer to call them: there they stand over the table,
    // always.
    <div
      data-table=""
      onPointerEnter={cover}
      onFocus={cover}
      className="relative my-3 flex min-w-0 flex-col gap-1"
    >
      <div
        ref={acts}
        data-table-acts=""
        className="absolute top-1 right-1.5 z-float flex gap-0.5 pointer-coarse:static pointer-coarse:self-end"
      >
        {shows && <LookButtons open={open} />}
        <CopyButton
          label="Copy table"
          text={() => (table.current && tableCopied(table.current)) || ""}
          className={BLOCK_ACT}
        />
      </div>
      <div data-table-block="">
        <div
          data-table-box=""
          data-all={all || undefined}
          onScroll={cover}
          className="scroll-fade-x overflow-x-auto overflow-y-hidden [--scroll-fade-reveal:1px] scroll-fade-6"
        >
          <table ref={table}>{children}</table>
        </div>
      </div>
      {long && (
        // As "Show more" of a long message. What a selection copies leaves
        // it out (`markdown-copy.ts`).
        <Button
          variant="ghost"
          size="xs"
          className="self-start text-muted-foreground"
          onClick={(event) => flip(event.currentTarget)}
        >
          {all ? "Show less" : `Show all ${rows} rows`}
        </Button>
      )}
    </div>
  )
}
