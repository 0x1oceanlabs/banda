/**
 * Where a widget moved with Alt goes, and the `[bar]` it writes
 * (ADR 0064). Pure, so plain tests cover it.
 */
import { movedTo, reordered, sameOrder } from "@banda/ui/lib/order"
import { OWN_RIGHT, PARTS, type Part } from "./placed"

/** Each part's ids, in order. */
export type Layout = Record<Part, readonly string[]>

/** `layout` with `id` taken out and put in `part` at `index`, counted
 * among that part's other ids. */
export function moved(
  layout: Layout,
  id: string,
  part: Part,
  index: number
): Layout {
  const next = {} as Record<Part, string[]>
  for (const one of PARTS) next[one] = layout[one].filter((x) => x !== id)
  next[part] = movedTo(next[part], id, index)
  return next
}

/** Whether two layouts stand the same. */
export function same(a: Layout, b: Layout): boolean {
  return PARTS.every((part) => sameOrder(a[part], b[part]))
}

/**
 * The lists `[bar]` gets once the shown widgets stand as `after`: those,
 * and each id of `bar`'s part the bar did not show, as a module's the
 * engine does not run now or the Pager in the new window, kept in its
 * part after the shown one it stood after, or first where it stood
 * first: so a move in one window leaves the other's Bar as it was. One
 * whose shown one moved to another part goes last.
 */
export function written(bar: Layout, shown: Layout, after: Layout): Layout {
  const drawn = new Set(PARTS.flatMap((part) => shown[part]))
  const next = {} as Record<Part, string[]>
  for (const part of PARTS)
    next[part] = reordered(bar[part], drawn, after[part])
  return next
}

/** `[bar]`'s `off` once the new window's Bar stands as `after`: Banda's
 * own (`OWN_RIGHT`) that no part holds are off, as the Person took them
 * off, and one back on a part is not; any other id it named stays
 * (#3920). */
export function offAfter(off: readonly string[], after: Layout): string[] {
  const on = new Set(PARTS.flatMap((part) => after[part]))
  return [
    ...off.filter((id) => !OWN_RIGHT.includes(id)),
    ...OWN_RIGHT.filter((id) => !on.has(id)),
  ]
}
