/**
 * Every icon of Lucide's, as the icon picker shows and searches them
 * (#4878): by its groups, in rows, and by a word. Pure but for the one
 * load, so plain tests cover it.
 */
import type icons from "./lucide-icons.json"
import type { IconLine } from "./lucide-icons.json"

export type { IconLine }
export type Icons = typeof icons

let loading: Promise<Icons> | undefined

/** The icons, read from their file the first time one asks: it is larger
 * than all else a page starts with. */
export function loadIcons(): Promise<Icons> {
  loading ??= import("./lucide-icons.json").then(
    (file) => file.default,
    (error: unknown) => {
      loading = undefined
      throw error
    }
  )
  return loading
}

/** A row of the picker: a part's title, or the icons beside each other. */
export type IconRow = string | IconLine[]

/** The rows of `parts`, each its title and its icons, `columns` in one. */
export function rowsOf(
  parts: readonly { title: string; icons: readonly IconLine[] }[],
  columns: number
): IconRow[] {
  const rows: IconRow[] = []
  for (const { title, icons } of parts) {
    if (icons.length === 0) continue
    rows.push(title)
    for (let at = 0; at < icons.length; at += columns)
      rows.push(icons.slice(at, at + columns))
  }
  return rows
}

/** The icon `name` is, by its name now or one it had. */
export const iconNamed = (icons: Icons, name: string | undefined) =>
  icons.icons.find(([now]) => now === name) ??
  icons.icons.find(([, , , was]) => name !== undefined && was.includes(name))

/** Each group and its icons, in the order of their titles. */
export const groupsOf = (icons: Icons) =>
  Object.entries(icons.groups)
    .map(([group, title]) => ({
      title,
      icons: icons.icons.filter(([, groups]) => groups.includes(group)),
    }))
    .sort((a, b) => a.title.localeCompare(b.title))

/** Whether a part of `text`, as "tree-pine" has two, begins with `asked`. */
const begins = (text: string, asked: string) =>
  text.startsWith(asked) ||
  text.includes(`-${asked}`) ||
  text.includes(` ${asked}`)

/** How well `icon` answers one word asked for: its name best, then a part
 * of its name, then a word Lucide says of it; 0 when it does not. */
function answers([name, , words, was]: IconLine, asked: string): number {
  if (name === asked || was.includes(asked)) return 9
  const near = [name, ...was].filter((one) => begins(one, asked))
  if (near.some((one) => one.split("-").includes(asked))) return 7
  if (near.length > 0) return 5
  if (words.includes(asked)) return 4
  return words.some((word) => begins(word, asked)) ? 2 : 0
}

/** The icons that answer every word of `query`: the one it names whole,
 * then the nearest, and of two as near the shorter name. */
export function findIcons(icons: Icons, query: string): IconLine[] {
  const asked = query
    .toLowerCase()
    .split(/[\s-]+/)
    .filter(Boolean)
  const whole = iconNamed(icons, asked.join("-"))
  return icons.icons
    .map((icon) => {
      if (icon === whole) return { icon, near: Infinity }
      const each = asked.map((word) => answers(icon, word))
      const all = each.every((one) => one > 0)
      return { icon, near: all ? each.reduce((a, b) => a + b, 0) : 0 }
    })
    .filter(({ near }) => near > 0)
    .sort((a, b) => b.near - a.near || a.icon[0].length - b.icon[0].length)
    .map(({ icon }) => icon)
}

/** An icon's place in the rows. */
export type Place = { row: number; column: number }

/** Where a key takes the icon in hand: one beside it, over the row's end,
 * or the one above or below, past a part's title. With none in hand, the
 * first from row `top` on, where the view starts. */
export function moved(
  rows: readonly IconRow[],
  from: Place | undefined,
  key: "ArrowDown" | "ArrowUp" | "ArrowLeft" | "ArrowRight",
  top = 0
): Place | undefined {
  const icons = (row: number) => {
    const one = rows[row]
    return typeof one === "string" ? undefined : one
  }
  /** The nearest row of icons from `row` on, `by` a row at a time. */
  const next = (row: number, by: 1 | -1) => {
    for (let at = row + by; at >= 0 && at < rows.length; at += by)
      if (icons(at)) return at
    return undefined
  }
  if (!from) {
    const row = next(top - 1, 1)
    return row === undefined ? undefined : { row, column: 0 }
  }
  const by = key === "ArrowDown" || key === "ArrowRight" ? 1 : -1
  if (key === "ArrowLeft" || key === "ArrowRight") {
    const column = from.column + by
    if (icons(from.row)?.[column]) return { row: from.row, column }
  }
  const row = next(from.row, by)
  if (row === undefined) return from
  const last = icons(row)!.length - 1
  if (key === "ArrowLeft") return { row, column: last }
  if (key === "ArrowRight") return { row, column: 0 }
  return { row, column: Math.min(from.column, last) }
}
