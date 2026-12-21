/**
 * The one rule that keeps a card from running out from under a click (ADR
 * 0098, decision 6, as amended 2026-11-14): the order does not change
 * while the pointer is over the list. What each card says stays live, a
 * card that left the tab, or was put off or archived, goes at once, and
 * one new to it waits for the pointer to leave. It is the window's own, as the pointer is: whatever
 * decides the list (`sidebarOf`), the window keeps it still under the
 * hand. Pure, so plain tests cover it.
 */
import type { Stand } from "@banda/ui/status"
import { closes, inBlock, type Item } from "./flat"
import { type PaneRow, rowsUnder } from "./panes"

/** Whether `item` draws a card: a Thread's, or a Project's that waits. */
const card = (item: Item) =>
  item.kind === "card" || item.piece.kind === "project"

/** Whether `item` is the open Task's card, in sections. */
const isOpen = (item: Item) => item.kind === "card" && item.open !== undefined

/** Whether a card drawn in `was` went from the Person's hands since:
 * put off or archived. The list in sections has it still, under Later or
 * the Archive, where it is new (#4830). */
const wentTo = (stand: Stand, was: Stand) =>
  stand !== was && (stand === "later" || stand === "archived")

/**
 * `fresh` in the order `drawn` drew it: each item of `drawn` where it
 * was, saying what `fresh` says of it now; a card in the part it was
 * drawn in. An item `fresh` has nowhere is dropped, and so is a card put
 * off or archived; one only `fresh` has
 * is not added, but the Panes of a Task opened since, which are one block
 * with its card wherever that is drawn. With no card left, `fresh` as it
 * is, so inbox zero and a tab's empty words show at once.
 */
export function stillOf(
  drawn: readonly Item[],
  fresh: readonly Item[]
): Item[] {
  const byKey = new Map(fresh.map((item) => [item.key, item]))
  // The rows `fresh` has under a card that `drawn` has not, by that card.
  // Not those of the closing section, which come and go at once.
  const had = new Set(
    drawn.filter((item) => !closes(item)).map((item) => item.key)
  )
  const waiting = new Map<string, PaneRow[]>()
  // The open Task's, which its card brings where it is drawn. One new to
  // a block drawn already waits too, as it would move the cards below.
  const block: PaneRow[] = []
  const opened = fresh.find(isOpen)?.key
  const before = drawn.find((item) => item.key === opened)
  const wasOpen = before !== undefined && isOpen(before)
  let above: string | undefined
  for (const item of fresh) {
    if (item.kind === "card") above = item.key
    else if (item.piece.kind !== "pane" || !item.piece.under) above = undefined
    else if (item.piece.under === "block") {
      if (!wasOpen || had.has(item.key)) block.push(item.piece.pane)
    } else if (above !== undefined && !had.has(item.key))
      waiting.set(above, [...(waiting.get(above) ?? []), item.piece.pane])
  }
  // The Panes, which close the list, come and go at once: none of them
  // is above a card, so none moves one.
  const still = drawn.flatMap((item): Item[] => {
    if (closes(item)) return []
    const latest = byKey.get(item.key)
    // Not one that left for the closing section, which has it already, nor
    // one of the block, which its card brings. One that left the block for
    // another section stands where it stood.
    if (latest?.kind === "piece" && item.kind === "piece") {
      if (closes(latest)) return []
      if (inBlock(latest)) return before ? [] : [item]
      return [inBlock(item) ? { ...latest, region: item.region } : latest]
    }
    if (latest?.kind === "card" && item.kind === "card") {
      if (wentTo(latest.stand, item.stand)) return []
      // Its Group's Panes that would come as rows under it wait on it as
      // icons: no row comes in above a card under the pointer.
      const panes = latest.panes ?? waiting.get(latest.key)
      return [
        {
          kind: "card",
          key: item.key,
          region: item.region,
          ...(item.place === undefined ? {} : { place: item.place }),
          ...(item.host === undefined ? {} : { host: item.host }),
          block: item.block,
          stand: item.stand,
          entry: latest.entry,
          ...(panes ? { panes } : {}),
          ...(latest.open ? { open: latest.open } : {}),
        },
        ...(latest.open ? rowsUnder(item, block, "block") : []),
      ]
    }
    return []
  })
  return still.some(card) ? [...still, ...fresh.filter(closes)] : [...fresh]
}
