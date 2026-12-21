import type { ActionKeys } from "@banda/contract/look"

/** The three shortcuts the card kept (#3927). The manifest tells the
 * look where an older binding goes. Only a key follows it, never an act. */
export const keyTarget: ReadonlyMap<string, string> = new Map([
  ["pane.next-height", "column.previous-width"],
  ["pane.focus-up-or-workspace", "pane.focus-up"],
  ["pane.focus-down-or-workspace", "pane.focus-down"],
])

/** An earlier engine may still be running (ADR 0086, decision 6). Read
 * only the keys it actually assigned, so freeing or moving one stands.
 * A current look leaves all three earlier ids empty (#5050). */
export function cardKeys(actions: ActionKeys[]): ActionKeys[] {
  if (!actions.some(({ id, keys }) => keys.length && keyTarget.has(id)))
    return actions
  const byId = new Map(actions.map(({ id, keys }) => [id, keys]))
  for (const [from, to] of keyTarget) {
    const keys = byId.get(from)
    if (!keys?.length) continue
    byId.set(to, [...(byId.get(to) ?? []), ...keys])
    byId.delete(from)
  }
  return Array.from(byId, ([id, keys]) => ({ id, keys }))
}
