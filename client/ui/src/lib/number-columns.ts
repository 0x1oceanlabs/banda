/**
 * Which columns of a table hold numbers, and what each is worth: a reply's
 * table and Files' put them on the right, and Files sorts by them. Pure,
 * so plain tests cover it.
 */

const MONEY = "[$€£¥₽]"
/** A number as a table's cell may write it: `-1,200.5`, `1 200`, `3e8`,
 * `12%`, `$7.40`, `90 ₽`. */
const NUMBER = new RegExp(
  `^[-+−]?${MONEY}?(?:\\d[\\d,_]*(?:[ \\u00a0\\u202f]\\d{3})*(?:\\.\\d*)?|\\.\\d+)(?:[eE][-+]?\\d+)?[ \\u00a0\\u202f]?(?:%|${MONEY})?$`
)

/** A dash alone, which says there is none. */
const NONE = /^[-–—]$/

/** Whether `cell` writes a number. */
export const isNumber = (cell: string): boolean => NUMBER.test(cell)

/** A number cell's value: `-1,200.5` is -1200.5, `12%` is 12. */
export const valueOf = (cell: string): number =>
  Number(cell.replace("−", "-").replace(/[^\d.eE+-]/g, ""))

/** Which columns hold numbers: every cell past the header that holds
 * something is one, or a dash for none. They are drawn on the right. */
export function numericColumns(
  rows: readonly (readonly string[])[]
): boolean[] {
  const columns = Math.max(0, ...rows.map((row) => row.length))
  return Array.from({ length: columns }, (_, column) => {
    const cells = rows
      .slice(1)
      .map((row) => row[column]?.trim() ?? "")
      .filter((cell) => cell && !NONE.test(cell))
    return cells.length > 0 && cells.every(isNumber)
  })
}
