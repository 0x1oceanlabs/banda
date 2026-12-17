/**
 * The order the Person gave things of which some are not on screen: the
 * bar's widgets, a Task's details. Pure, so plain tests cover it.
 */

/** Every id in the Person's order: `order` as their file has it, with each
 * of `known` it leaves out, as one newer than the file, after the one it
 * comes after there, or first. */
export function inOrder(
  order: readonly string[],
  known: readonly string[]
): string[] {
  const ids = [...new Set(order)]
  known.forEach((id, at) => {
    if (!ids.includes(id))
      ids.splice(ids.indexOf(known[at - 1] ?? "") + 1, 0, id)
  })
  return ids
}

/**
 * `order` once the `drawn` ones stand as `after`, which may hold fewer or
 * more of them, as one that went to another list: each id not drawn, as
 * an App's that does not run here, stays after the drawn one it stood
 * after, or first where it stood first; one whose drawn one is not in
 * `after` goes last. So a move in one window leaves another's as it was.
 */
export function reordered(
  order: readonly string[],
  drawn: ReadonlySet<string>,
  after: readonly string[]
): string[] {
  // Each id not drawn, by the drawn one before it ("" where none is).
  const behind = new Map<string, string[]>()
  let last = ""
  for (const id of order)
    if (drawn.has(id)) last = id
    else if (behind.has(last)) behind.get(last)!.push(id)
    else behind.set(last, [id])
  const stays = new Set(after)
  const ids = [...(behind.get("") ?? [])]
  for (const id of after) ids.push(id, ...(behind.get(id) ?? []))
  for (const [anchor, kept] of behind)
    if (anchor !== "" && !stays.has(anchor)) ids.push(...kept)
  return [...new Set(ids)]
}

/** `ids` with `id` taken out and put at `index` among the others. */
export function movedTo(
  ids: readonly string[],
  id: string,
  index: number
): string[] {
  const others = ids.filter((one) => one !== id)
  others.splice(Math.max(0, Math.min(index, others.length)), 0, id)
  return others
}

/** Whether two lists hold the same, in the same order. */
export function sameOrder(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((id, i) => b[i] === id)
}
