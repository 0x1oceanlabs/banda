import {
  ChevronDownIcon,
  ChevronUpIcon,
  Maximize2Icon,
  PanelRightIcon,
} from "lucide-react"
import {
  createContext,
  type ReactNode,
  useContext,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import { tableCopied } from "../lib/markdown-copy"
import { Button } from "./button"
import { CopyButton } from "./copy-button"

/** The rows a reply's table shows before Expand all rows (ADR 0193,
 * decision 1). The height they take is the stylesheet's (`globals.css`,
 * `--table-rows`). */
export const TABLE_ROWS = 10

/** How the host looks at a reply's `nth` table whole (ADR 0193, decision
 * 2): in Quick Look, or kept as a Pane beside; none where it gives no way,
 * as in a file's Markdown. */
export type ShowTable = (nth: number) => void
const Shows = createContext<{ look: ShowTable; keep: ShowTable } | null>(null)

/** The host's way to look at the tables of the Markdown inside. */
export function MarkdownTables({
  look,
  keep,
  children,
}: {
  look: ShowTable
  keep: ShowTable
  children: ReactNode
}) {
  const shows = useMemo(() => ({ look, keep }), [look, keep])
  return <Shows value={shows}>{children}</Shows>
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
    const rows = drawn.querySelectorAll("tbody > tr").length
    const columns = drawn.querySelector("tr")?.children.length ?? 0
    if (rows !== size.rows || columns !== size.columns)
      setSize({ rows, columns })
  })
  const long = size.rows > TABLE_ROWS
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
  const show = (how: ShowTable) => {
    const at = nth()
    if (at >= 0) how(at)
  }
  return (
    <div className="my-2 flex min-w-0 flex-col gap-0.5">
      <div className="flex justify-end gap-0.5">
        {shows && (
          <>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label="Quick Look"
              title="Quick Look"
              onClick={() => show(shows.look)}
            >
              <Maximize2Icon />
            </Button>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label="Open as Pane"
              title="Open as Pane"
              onClick={() => show(shows.keep)}
            >
              <PanelRightIcon />
            </Button>
          </>
        )}
        <CopyButton
          label="Copy table"
          text={() => (table.current && tableCopied(table.current)) || ""}
        />
      </div>
      <div data-table-box="" data-all={(long && all) || undefined}>
        <table ref={table}>{children}</table>
      </div>
      {long && (
        // What a selection copies leaves it out (`markdown-copy.ts`).
        <div className="flex items-center gap-2 text-meta text-muted-foreground select-none">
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
