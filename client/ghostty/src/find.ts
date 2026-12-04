/**
 * Find in a terminal (#1833): where words show in the text of its whole
 * screen, as `screenText` gives it, one line a row. Banda's own, beside
 * T3's adapter.
 */

/** The blocks whose letters take two cells, as a terminal draws them
 * (Unicode's East Asian Wide and Fullwidth, and the emoji): the main
 * ones, so a place found after them lands in its cell. */
const WIDE: readonly (readonly [number, number])[] = [
  [0x1100, 0x115f],
  [0x2e80, 0x303e],
  [0x3041, 0x33ff],
  [0x3400, 0x4dbf],
  [0x4e00, 0x9fff],
  [0xa000, 0xa4cf],
  [0xac00, 0xd7a3],
  [0xf900, 0xfaff],
  [0xfe30, 0xfe4f],
  [0xff00, 0xff60],
  [0xffe0, 0xffe6],
  [0x1f300, 0x1f64f],
  [0x1f900, 0x1f9ff],
  [0x20000, 0x3fffd],
]

function isWide(code: number): boolean {
  return WIDE.some(([first, last]) => code >= first && code <= last)
}

/** One place the words show: its first cell on the screen, and how many
 * cells they take. */
export type Found = {
  readonly x: number
  readonly y: number
  readonly cells: number
}

/** Where `query` shows in `text`, in any case, from the top: its rows
 * start at the screen's row `start.y`, its first at column `start.x`. A
 * wide letter takes two cells. None for no words. */
export function findIn(
  text: string,
  start: { readonly x: number; readonly y: number },
  query: string
): Found[] {
  const wanted = query.toLocaleLowerCase()
  if (!wanted) return []
  const found: Found[] = []
  text.split("\n").forEach((line, index) => {
    const lower = line.toLocaleLowerCase()
    // The cell each letter of the line starts at.
    const cells: number[] = []
    let cell = index === 0 ? start.x : 0
    for (const letter of line) {
      for (let unit = 0; unit < letter.length; unit++) cells.push(cell)
      cell += isWide(letter.codePointAt(0)!) ? 2 : 1
    }
    cells.push(cell)
    for (
      let at = lower.indexOf(wanted);
      at >= 0;
      at = lower.indexOf(wanted, at + 1)
    ) {
      const first = cells[at]!
      const end = cells[at + wanted.length] ?? cell
      found.push({ x: first, y: start.y + index, cells: end - first })
    }
  })
  return found
}
