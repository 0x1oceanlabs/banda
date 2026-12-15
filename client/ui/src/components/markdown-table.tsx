import { ChevronDownIcon, ChevronUpIcon } from "lucide-react"
import { type ReactNode, useLayoutEffect, useRef, useState } from "react"
import { extractTableDataFromElement, tableDataToTSV } from "streamdown"
import type { Copied } from "../lib/clipboard"
import { Button } from "./button"
import { CopyButton } from "./copy-button"

/** The rows a reply's table shows before Expand all rows (ADR 0193,
 * decision 1). The height they take is the stylesheet's (`globals.css`,
 * `--table-rows`). */
export const TABLE_ROWS = 10

/** A table as Copy writes it: its cells by tabs and its rows by lines,
 * as Streamdown reads them, and its HTML beside, so a sheet or a
 * document takes it whole. */
export function tableCopied(table: HTMLTableElement): Copied {
  const text = tableDataToTSV(extractTableDataFromElement(table))
  return { text, html: table.outerHTML }
}

/**
 * A table a reply writes, in the Thread (ADR 0193, decision 1; #3522): a
 * window of about ten rows that scrolls inside itself, its header and
 * first column kept in place, its buttons above it, always shown. Under
 * a longer one, its size and Expand all rows, which grows it in place
 * and folds it back.
 */
export function MarkdownTable({ children }: { children?: ReactNode }) {
  const table = useRef<HTMLTableElement>(null)
  const [size, setSize] = useState({ rows: 0, columns: 0 })
  const [all, setAll] = useState(false)
  // Counted as drawn: a reply that streams grows its table.
  useLayoutEffect(() => {
    const drawn = table.current
    if (!drawn) return
    const rows = [...drawn.tBodies].reduce(
      (sum, body) => sum + body.rows.length,
      0
    )
    const columns = drawn.rows[0]?.cells.length ?? 0
    if (rows !== size.rows || columns !== size.columns)
      setSize({ rows, columns })
  })
  const long = size.rows > TABLE_ROWS
  return (
    <div data-table-block="" className="my-2 flex min-w-0 flex-col gap-0.5">
      <div className="flex justify-end gap-0.5">
        <CopyButton
          label="Copy table"
          text={() => (table.current ? tableCopied(table.current) : "")}
        />
      </div>
      <div data-table-box="" data-all={(long && all) || undefined}>
        <table ref={table} data-streamdown="table">
          {children}
        </table>
      </div>
      {long && (
        <div className="flex items-center gap-2 text-meta text-muted-foreground">
          <span>
            {size.rows} rows · {size.columns} columns
          </span>
          <Button
            variant="ghost"
            size="xs"
            aria-expanded={all}
            onClick={() => setAll(!all)}
          >
            {all ? "Fold" : "Expand all rows"}
            {all ? <ChevronUpIcon /> : <ChevronDownIcon />}
          </Button>
        </div>
      )}
    </div>
  )
}
