/**
 * Files' tables (ADR 0073, decision 6): a CSV or a TSV as rows under a
 * header that stays, its columns as wide as their first rows need, its
 * numbers on the right; its source a toggle away. Its delimiter is
 * sniffed. The file is looked through once, in ranges of the file host,
 * for where its rows start, and only the rows in view are read again and
 * parsed, so a file of a million rows scrolls as one of ten. A reply's
 * table, which is small, shows its cells' words whole instead (`kept.wholeCells`).
 */
import {
  type CSSProperties,
  type ReactNode,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import { InHeader } from "@banda/ui/components/pane-header"
import { VirtualList } from "@banda/ui/components/virtual-list"
import { numericColumns } from "@banda/ui/lib/number-columns"
import { extensionOf } from "@banda/ui/lib/previewers"
import { cn } from "@banda/ui/lib/utils"
import { problem } from "@banda/ui/lib/words"
import type { PreviewProps } from "@banda/ui/module"
import {
  ArrowDownIcon,
  ArrowUpIcon,
  CodeIcon,
  FileWarningIcon,
} from "lucide-react"
import { Card, Loading } from "../Facts"
import { HeaderButton } from "../HeaderButton"
import {
  type Delimiter,
  delimiterWord,
  parseRows,
  RowStarts,
  type Sort,
  shownCell,
  sniff,
  sortAfter,
  sortedRows,
  sortOf,
  WIDEST,
  widthsOf,
} from "../table"
import { countWords } from "../words"
import CodeView from "./code"
import { useRuns } from "./runs"

/** How much is read at once while the rows are found. */
const CHUNK = 1024 * 1024
/** How many rows are parsed together, and how many such runs are kept;
 * the first run sizes the columns. */
export const BLOCK_ROWS = 256
const BLOCK = BLOCK_ROWS
const KEPT = 64
/** A row's height, in px. */
const HEIGHT = 26
/** The most columns drawn. */
const MOST_COLUMNS = 500
/** The least width of a table over the whole window, in its own px, which
 * are drawn larger there: its columns share what they do not need. */
const WHOLE_LEAST = 608
/** The room a sort's arrow takes beside a header's name, in px. */
const ARROW = 18
/** The most cells drawn all at once, their rows as tall as their words. */
const WRAP_MOST = 20_000
/** How narrow a column whose words wrap may get, in px, near a
 * reply's. */
const WRAP_LEAST = 160
/** The largest table sorted, in bytes: it is read and sorted whole. */
const SORT_MOST = 8 * 1024 * 1024

export default function TableView(props: PreviewProps) {
  const { kept, keep, keeps = true } = props
  const source = kept.source === true
  return (
    <>
      {keeps && (
        <InHeader>
          <HeaderButton
            label="Source"
            on={source}
            onClick={() => keep({ ...kept, source: !source })}
          >
            <CodeIcon />
          </HeaderButton>
        </InHeader>
      )}
      {source ? <CodeView {...props} /> : <Csv {...props} />}
    </>
  )
}

/** Where the rows of a table start, as it is looked through. */
type Found =
  | { path: string; refused: string }
  | {
      path: string
      delimiter: Delimiter
      starts: RowStarts
      /** How far it has been looked through, 0 to 1. */
      done: number
    }

function Csv({ file, read, kept, keep }: PreviewProps) {
  const found = useRowStarts(file, read)
  const rows = useRows(found, read)
  // The sort clicked here, of this file: a look that keeps nothing, as
  // Columns' last column, sorts too.
  const [clicked, setClicked] = useState<{
    path: string
    sort: Sort | null
  } | null>(null)
  const sort = clicked?.path === file.path ? clicked.sort : sortOf(kept.sort)
  // A table is sorted once it is read whole, and if it is small enough.
  const whole =
    found !== null &&
    "done" in found &&
    found.done >= 1 &&
    !found.starts.full &&
    (file.size ?? 0) <= SORT_MOST
  const sorted = useSorted(found, read, whole ? sort : null)
  const sortable = whole && sorted !== "unread"
  const shown = sorted === "unread" ? null : sorted
  if (found === null) return <Loading />
  if ("refused" in found)
    return (
      <Card
        icon={<FileWarningIcon />}
        title="This table cannot be read"
        note={found.refused}
      />
    )
  const { starts, delimiter, done } = found
  const parted = delimiterWord(delimiter, extensionOf(found.path))
  const count = starts.count
  if (count === 0 && done >= 1)
    return <Card icon={<FileWarningIcon />} title="This table is empty" />
  return (
    <Table
      label={file.name}
      count={shown ? shown.length : count}
      row={shown ? (index) => shown[index] : rows.row}
      want={shown ? noWant : rows.want}
      first={rows.first}
      wrap={kept.wholeCells === true}
      sort={shown && sort}
      onSort={
        sortable
          ? (column) => {
              const next = sortAfter(sort, column)
              setClicked({ path: file.path, sort: next })
              keep({ ...kept, sort: next })
            }
          : undefined
      }
      foot={
        <>
          <span>
            {countWords(Math.max(0, count - 1), "row")}
            {rows.first &&
              ` · ${countWords(rows.first[0]?.length ?? 0, "column")}`}
            {parted && ` · ${parted}`}
          </span>
          {done < 1 && (
            <span className="tabular-nums">
              Reading… {Math.floor(done * 100)}%
            </span>
          )}
          {starts.full && (
            <span>
              Only its first {countWords(starts.most - 1, "row")} are shown.
            </span>
          )}
        </>
      }
    />
  )
}

/** The rows of a table the view is asked to sort: read whole once, then
 * sorted, the header first; none while they are read, and `unread` when
 * they cannot be, so the table is shown as it is. */
function useSorted(
  found: Found | null,
  read: PreviewProps["read"],
  sort: Sort | null
): string[][] | null | "unread" {
  const reader = useRef(read)
  useEffect(() => {
    reader.current = read
  })
  const starts = found && "starts" in found ? found.starts : null
  const delimiter = found && "starts" in found ? found.delimiter : ","
  const asked = sort !== null && starts !== null
  // The rows read whole, of the table they were read for.
  const [whole, setWhole] = useState<{
    starts: RowStarts
    rows: string[][] | "unread"
  } | null>(null)
  const have = whole?.starts === starts
  useEffect(() => {
    if (!asked || !starts || have) return
    let gone = false
    reader.current().then(
      (bytes) =>
        gone ||
        setWhole({
          starts,
          rows: parseRows(new TextDecoder().decode(bytes), delimiter),
        }),
      () => gone || setWhole({ starts, rows: "unread" })
    )
    return () => {
      gone = true
    }
  }, [asked, starts, delimiter, have])
  const rows = have ? whole.rows : null
  const column = sort?.column
  const down = sort?.down
  return useMemo(
    () =>
      rows === "unread"
        ? rows
        : rows && column !== undefined
          ? sortedRows(rows, { column, down: down === true })
          : null,
    [rows, column, down]
  )
}

/** A table read whole asks for no rows as they come into view. */
const noWant = () => {}

/** Where the rows of `file` start, found as it is read in chunks; the
 * last file's while the next is read. */
function useRowStarts(
  file: PreviewProps["file"],
  read: PreviewProps["read"]
): Found | null {
  const [found, setFound] = useState<Found | null>(null)
  const reader = useRef(read)
  useEffect(() => {
    reader.current = read
  })
  const { path, modified, size } = file
  const ready = file.url !== undefined
  useEffect(() => {
    if (!ready) return
    let gone = false
    const look = async () => {
      const whole = size ?? 0
      const chunk = (from: number) =>
        whole === 0
          ? Promise.resolve(new Uint8Array())
          : reader.current({ from, to: Math.min(whole, from + CHUNK) - 1 })
      const first = await chunk(0)
      if (gone) return
      const delimiter = sniff(
        new TextDecoder().decode(first.subarray(0, 64 * 1024)),
        extensionOf(path)
      )
      const starts = new RowStarts(delimiter)
      for (let from = 0, bytes = first; ;) {
        starts.push(bytes)
        from += bytes.length
        const done = whole === 0 || starts.full ? 1 : from / whole
        // A new object each time, so the table draws the rows found.
        setFound({ path, delimiter, starts, done })
        if (done >= 1 || bytes.length === 0) return
        bytes = await chunk(from)
        if (gone) return
      }
    }
    look().catch(
      (error: unknown) => gone || setFound({ path, refused: problem(error) })
    )
    return () => {
      gone = true
    }
  }, [path, modified, size, ready])
  return found
}

/** The rows of a table being shown: each parsed as a run of rows comes
 * into view, the runs read longest ago forgotten. */
function useRows(found: Found | null, read: PreviewProps["read"]) {
  const reader = useRef(read)
  useEffect(() => {
    reader.current = read
  })
  const starts = found && "starts" in found ? found.starts : null
  const delimiter = found && "starts" in found ? found.delimiter : ","
  const done = found && "done" in found ? found.done : 0
  // The runs parsed, for these starts: another file's are dropped.
  const blocks = useRuns<string[][]>(starts, KEPT)

  const want = useCallback(
    (first: number, last: number) => {
      if (!starts || !blocks.current) return
      const lastBlock = Math.floor((starts.count - 1) / BLOCK)
      // The first and the last runs stay: they size the columns.
      const stays = (block: number) => block === 0 || block === lastBlock
      for (
        let block = Math.floor(first / BLOCK);
        block <= Math.floor(last / BLOCK);
        block++
      ) {
        const end = Math.min(starts.count, (block + 1) * BLOCK) - 1
        // A run is read once all its rows are found.
        const whole = done >= 1 || (block + 1) * BLOCK < starts.count
        if (end < block * BLOCK || !whole) continue
        const from = starts.start(block * BLOCK)
        const to = starts.end(end) - 1
        const parse = async () =>
          parseRows(
            new TextDecoder().decode(
              to < from ? new Uint8Array() : await reader.current({ from, to })
            ),
            delimiter
          )
        blocks.want(block, parse, stays)
      }
    },
    // A new `found` brings more rows, which may finish a run.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [found, blocks.want, blocks.current]
  )
  // The header and the first rows, and once all are found the last,
  // which size the columns: an id grows as the rows go on.
  const count = starts?.count ?? 0
  const lastBlock = done >= 1 && count > 0 ? Math.floor((count - 1) / BLOCK) : 0
  useEffect(() => {
    want(0, 0)
    if (lastBlock > 0) want(lastBlock * BLOCK, lastBlock * BLOCK)
  }, [want, lastBlock])
  const row = (index: number) =>
    blocks.get(Math.floor(index / BLOCK))?.[index % BLOCK]
  const head = blocks.get(0)
  const tail = lastBlock > 0 ? blocks.get(lastBlock) : undefined
  const sample = useMemo(
    () => (head ? (tail ? [...head, ...tail] : head) : null),
    [head, tail]
  )
  return { row, want, first: sample }
}

/** The width of a cell's text, in the table's font. */
function useMeasure(): (text: string) => number {
  return useMemo(() => {
    const context = document.createElement("canvas").getContext("2d")
    const family = getComputedStyle(document.body).fontFamily || "sans-serif"
    if (context) context.font = `12px ${family}`
    // Room for the cell's padding beside its text. Numbers are drawn
    // with figures of one width, as wide as a 0 is.
    return (text: string) => {
      const even = text.replace(/\d/g, "0")
      return (context ? context.measureText(even).width : text.length * 7) + 18
    }
  }, [])
}

/**
 * Rows of cells under a header that stays, the first row's: a CSV's, or
 * a workbook's sheet. Only the rows in view are drawn; `row` gives each
 * once it is read, and `want` asks for those coming into view. `first`,
 * the first rows and maybe the last, sizes the columns; its first is the
 * header.
 */
export function Table({
  label,
  count,
  row,
  want,
  first,
  foot,
  wrap = false,
  sort = null,
  onSort,
}: {
  label: string
  /** How many rows, the header's too. */
  count: number
  row: (index: number) => readonly string[] | undefined
  want: (first: number, last: number) => void
  first: readonly (readonly string[])[] | null
  foot: ReactNode
  /** Its cells' words show whole, each row as tall as them, as a reply's
   * table (#5915): all rows are drawn then, so only of a table of
   * {@link WRAP_MOST} cells or fewer. */
  wrap?: boolean
  /** How the rows are sorted, shown on their column's header. */
  sort?: Sort | null
  /** Sorts by a column, as a click on its header asks; none where the
   * rows cannot be. */
  onSort?: (column: number) => void
}) {
  const measure = useMeasure()
  const sortable = onSort !== undefined
  const wraps = wrap && count * (first?.[0]?.length ?? 1) <= WRAP_MOST
  useEffect(() => {
    if (wraps) want(0, count - 1)
  }, [wraps, want, count])
  const widths = useMemo(
    () =>
      first
        ? widthsOf(first, measure)
            .slice(0, MOST_COLUMNS)
            // A header that sorts has room beside its name for its arrow.
            .map((width, column) =>
              !sortable
                ? width
                : Math.max(
                    width,
                    Math.min(WIDEST, measure(first[0]?.[column] ?? "") + ARROW)
                  )
            )
        : [],
    [first, measure, sortable]
  )
  const numeric = useMemo(() => (first ? numericColumns(first) : []), [first])
  // The row numbers' column, as wide as the last's.
  const numbers = Math.ceil(measure(String(count))) + 4
  const across = (columns: number[]) =>
    `calc(var(--numbers) + ${columns.reduce((sum, one) => sum + one, 0)}px)`
  const width = across(widths)
  // Columns whose words wrap give way to what the view has, to a least.
  const leasts = widths.map((one) => Math.min(one, WRAP_LEAST))
  const rowWidth = wraps ? { minWidth: across(leasts) } : { width }
  const header = first?.[0] ?? []
  // The list's rows are the table's past its header.
  const wanted = useCallback(
    (from: number, to: number) => want(from + 1, to + 1),
    [want]
  )

  const shown = wraps ? (text: string) => text : shownCell
  const cells = (
    cells: readonly string[] | undefined,
    head: boolean
  ): ReactNode =>
    widths.map((width, column) => {
      const text = cells?.[column] ?? ""
      const sorts = head && onSort !== undefined
      const sorted = head && sort?.column === column ? sort : null
      const Arrow = sorted?.down ? ArrowDownIcon : ArrowUpIcon
      return (
        <div
          key={column}
          role={head ? "columnheader" : "cell"}
          aria-sort={
            sorts
              ? sorted
                ? sorted.down
                  ? "descending"
                  : "ascending"
                : "none"
              : undefined
          }
          title={
            !wraps && (text.length > 24 || text.includes("\n"))
              ? text
              : undefined
          }
          style={{ width, minWidth: wraps ? leasts[column] : undefined }}
          className={cn(
            "border-r border-border/50 px-2 in-data-whole:grow in-data-whole:border-r-0",
            wraps
              ? "self-stretch py-1 wrap-anywhere whitespace-pre-wrap"
              : "shrink-0 truncate",
            numeric[column] && "text-right",
            numeric[column] && !head && "tabular-nums",
            sorts && "self-stretch p-0"
          )}
        >
          {sorts ? (
            <button
              type="button"
              onClick={() => onSort(column)}
              className={cn(
                "flex size-full items-center gap-1 px-2 font-medium hover:bg-muted/60",
                numeric[column] && "flex-row-reverse"
              )}
            >
              <span className={wraps ? undefined : "truncate"}>
                {shown(text)}
              </span>
              {sorted && <Arrow className="size-3 shrink-0" />}
            </button>
          ) : (
            shown(text)
          )}
        </div>
      )
    })

  const line = (index: number, style: CSSProperties) => {
    const cellsOf = row(index + 1)
    return (
      <div
        key={index}
        role="row"
        aria-rowindex={index + 2}
        style={{ ...style, ...rowWidth }}
        className="flex items-center border-b border-border/40 hover:bg-muted/40 in-data-whole:min-w-full"
      >
        <div
          role="rowheader"
          className={cn(
            "sticky left-0 flex w-(--numbers) shrink-0 items-center justify-end self-stretch bg-background pr-2 text-muted-foreground tabular-nums in-data-whole:hidden",
            wraps && "items-start py-1"
          )}
        >
          {index + 1}
        </div>
        {cellsOf ? (
          cells(cellsOf, false)
        ) : (
          <div className="px-2 text-muted-foreground/50">…</div>
        )}
      </div>
    )
  }

  if (!first) return <Loading />
  const head = (
    <div
      role="row"
      aria-rowindex={1}
      style={rowWidth}
      className="flex min-h-7 items-center border-b bg-background font-medium in-data-whole:min-w-full"
    >
      <div className="sticky left-0 w-(--numbers) shrink-0 self-stretch bg-background in-data-whole:hidden" />
      {cells(header, true)}
    </div>
  )
  const table = {
    role: "table",
    "aria-label": label,
    "aria-rowcount": count,
    tabIndex: 0,
    className: "min-h-0 flex-1 text-meta outline-none select-text",
  }
  return (
    <div
      data-own-size=""
      // Over the whole window, a sheet as tall as the table, and as wide or
      // wider, read larger than in the reply, with no row numbers and no count.
      style={
        {
          "--numbers": `${numbers}px`,
          "--wide": `max(${WHOLE_LEAST}px, ${width})`,
        } as CSSProperties
      }
      className="flex min-h-0 flex-1 flex-col in-data-whole:m-auto in-data-whole:max-h-full in-data-whole:w-(--wide) in-data-whole:max-w-full in-data-whole:flex-none in-data-whole:overflow-hidden in-data-whole:rounded-card in-data-whole:bg-background in-data-whole:[--numbers:0px]! in-data-whole:[zoom:1.25]"
    >
      {wraps ? (
        <div {...table} className={cn(table.className, "overflow-auto")}>
          <div style={rowWidth}>
            <div className="sticky top-0 z-raised">{head}</div>
            {Array.from({ length: Math.max(0, count - 1) }, (_, index) =>
              line(index, { minHeight: HEIGHT })
            )}
          </div>
        </div>
      ) : (
        <VirtualList
          {...table}
          count={Math.max(0, count - 1)}
          rowHeight={HEIGHT}
          width={width}
          row={line}
          onRange={wanted}
          header={head}
        />
      )}
      <div className="flex shrink-0 flex-wrap items-center gap-x-3 border-t px-3 py-1 text-meta text-muted-foreground in-data-whole:has-[>:only-child]:hidden">
        {foot}
      </div>
    </div>
  )
}
