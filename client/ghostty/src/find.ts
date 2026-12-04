/**
 * Find in a terminal (#1833): where words show in the text of its whole
 * screen, as `screenText` gives it, one line a row; and the cells a place
 * takes, read from the row as Ghostty holds it. Banda's own, beside T3's
 * adapter.
 */
import {
  GHOSTTY_CELL_WIDE,
  ghosttyCellTextAt,
  ghosttyCellWide,
  type GhosttyGrid,
} from "./t3/core"

/** One place the words show: the screen's row, the column its row's
 * text starts at, and where in that text they start and how long they
 * are, in UTF-16 units. */
export type Found = {
  readonly y: number
  readonly from: number
  readonly at: number
  readonly length: number
}

/** `text` in lower case, each letter kept its length, so an offset in it
 * is one in `text`; not by the locale, so `I` is `i`. At once where no
 * letter changes its length, as almost always. */
function folded(text: string): string {
  const lower = text.toLowerCase()
  if (lower.length === text.length) return lower
  let out = ""
  for (const letter of text) {
    const one = letter.toLowerCase()
    out += one.length === letter.length ? one : letter
  }
  return out
}

/** Where `query` shows in `text`, in any case, from the top: its rows
 * start at the screen's `start`, its first row at `start.x`. None for no
 * words. */
export function findIn(
  text: string,
  start: { readonly x: number; readonly y: number },
  query: string
): Found[] {
  const wanted = folded(query)
  if (!wanted) return []
  const lower = folded(text)
  const found: Found[] = []
  // The row a place is on, counted as the search goes down.
  let row = 0
  let rowStart = 0
  for (
    let at = lower.indexOf(wanted);
    at >= 0;
    at = lower.indexOf(wanted, at + 1)
  ) {
    for (let line = lower.indexOf("\n", rowStart); line >= 0 && line < at;) {
      row++
      rowStart = line + 1
      line = lower.indexOf("\n", rowStart)
    }
    // Words with a line break in them are on no one row.
    if (lower.lastIndexOf("\n", at + wanted.length - 1) >= at) continue
    found.push({
      y: start.y + row,
      from: row === 0 ? start.x : 0,
      at: at - rowStart,
      length: wanted.length,
    })
  }
  return found
}

/** The first and last cell `found` takes in the viewport's `row` of
 * `grid`, as Ghostty drew it: a wide letter's two cells, a cluster's one,
 * a blank cell a space, as the screen's text has them. None when the row
 * holds less text than that. */
export function cellsOf(
  grid: GhosttyGrid,
  row: number,
  found: Found
): { readonly first: number; readonly last: number } | null {
  // The cell each UTF-16 unit of the row's text is drawn in.
  const cellOf: number[] = []
  for (let x = found.from; x < grid.cols; x++) {
    const index = row * grid.cols + x
    if (ghosttyCellWide(grid, index) === GHOSTTY_CELL_WIDE.spacerTail) continue
    const text = ghosttyCellTextAt(grid, index) || " "
    for (let unit = 0; unit < text.length; unit++) cellOf.push(x)
  }
  const first = cellOf[found.at]
  const lastUnit = cellOf[found.at + found.length - 1]
  if (first === undefined || lastUnit === undefined) return null
  // A wide letter's second cell is its spacer: the grid marks that one.
  const next = lastUnit + 1
  const wide =
    next < grid.cols &&
    ghosttyCellWide(grid, row * grid.cols + next) ===
      GHOSTTY_CELL_WIDE.spacerTail
  return { first, last: wide ? next : lastUnit }
}
