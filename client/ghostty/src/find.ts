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

/** One place the words show: the screen's row, and where in that row's
 * text they start and how long they are, in UTF-16 units. */
export type Found = {
  readonly y: number
  readonly at: number
  readonly length: number
}

/** `text` in lower case, a letter at a time, each kept its length: an
 * offset in it is one in `text`. Not by the locale, so `I` is `i`. */
function folded(text: string): string {
  let out = ""
  for (const letter of text) {
    const lower = letter.toLowerCase()
    out += lower.length === letter.length ? lower : letter
  }
  return out
}

/** Where `query` shows in `text`, in any case, from the top: its rows
 * start at the screen's row `top`. None for no words. */
export function findIn(text: string, top: number, query: string): Found[] {
  const wanted = folded(query)
  if (!wanted) return []
  const found: Found[] = []
  folded(text)
    .split("\n")
    .forEach((line, index) => {
      for (
        let at = line.indexOf(wanted);
        at >= 0;
        at = line.indexOf(wanted, at + 1)
      ) {
        found.push({ y: top + index, at, length: wanted.length })
      }
    })
  return found
}

/** The first and last cell `found` takes in the viewport's `row` of
 * `grid`, as Ghostty drew it: a wide letter's two cells, a cluster's one,
 * a blank cell a space, as the screen's text has them. The row's first
 * line starts at `from`. None when the row holds less text than that. */
export function cellsOf(
  grid: GhosttyGrid,
  row: number,
  from: number,
  found: Found
): { readonly first: number; readonly last: number } | null {
  // The cell each UTF-16 unit of the row's text is drawn in.
  const cellOf: number[] = []
  for (let x = from; x < grid.cols; x++) {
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
