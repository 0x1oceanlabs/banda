/**
 * The one rule that keeps a card from running out from under a click (ADR
 * 0098, decision 6, as amended 2027-01-01): the order does not change
 * while the pointer is over the list. What each card says stays live, a
 * card that left the tab, or was put off or archived, goes at once, and
 * one new to it comes at once at its part's end (`letIn`), unless that
 * would move what is under the pointer or above it: then it waits for the
 * pointer to leave. The Arcs alone stand as
 * the Person drops them. Whatever decides the
 * list (`sidebarOf`), the window keeps it still under the hand.
 */
import { closes, inBlock, inOrder, isHead, type Item } from "./flat"
import { type PaneRow, rowsUnder } from "./panes"

/** Whether `item` draws a card: a Thread's, or a Project's that waits. */
const card = (item: Item) =>
  item.kind === "card" || item.piece.kind === "project"

/** Whether `item` is the open Task's card, in sections. */
const isOpen = (item: Item) => item.kind === "card" && item.open !== undefined

/**
 * `fresh` in the order `drawn` drew it: each item of `drawn` where it
 * was, saying what `fresh` says of it now; a card in the part it was
 * drawn in. An item `fresh` has nowhere is dropped, and so is a card put
 * off or archived. New items wait for `letIn`, except for the Panes of a Task
 * opened since, which are one block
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
      // Even unfolded, Later and Archive receive the card as new (#4830).
      const { stand } = latest
      if (stand !== item.stand && (stand === "later" || stand === "archived"))
        return []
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
  if (!still.some(card)) return [...fresh]
  // Only the Person's own hand changes the Arcs' order, and what it
  // dropped stays where it was let go.
  const arcs = fresh.filter(isArc).map(({ key }) => key)
  return [...inOrder(still, arcs), ...fresh.filter(closes)]
}

/** Whether `item` is an Arc's line. */
const isArc = (item: Item) => item.kind === "piece" && item.piece.kind === "arc"

type CardItem = Extract<Item, { kind: "card" }>

/** Whether `item` heads what follows it: a head, or Open's hairline. */
const heads = (item: Item) =>
  isHead(item) || (item.kind === "piece" && item.piece.kind === "divider")

/** Whether `item` may come while the pointer is over the list: a Task's
 * card, but one put off or archived, which makes room where it was, and a
 * child at work, whose place is under its parent. */
const comes = (item: Item): item is CardItem =>
  item.kind === "card" &&
  item.stand !== "later" &&
  item.stand !== "archived" &&
  !item.entry.child?.under

/** The list while the pointer is over it: as it was last drawn, and the
 * keys of the cards that came since. */
export type Held = { items: readonly Item[]; came: ReadonlySet<string> }

/**
 * `held` with each card that `fresh` has and it has not at the end of its
 * part, and a part not drawn yet after the one before it, its head with
 * it. One that came so goes on to its next part's end, as a Task begun
 * works first and then asks. `below` says whether the pointer is above
 * the lower edge of the row of that key, or above them all with none: a
 * card comes and goes only there, or it waits. `held` itself when nothing
 * changed.
 */
export function letIn(
  held: Held,
  fresh: readonly Item[],
  below: (key: string | undefined) => boolean
): Held {
  const was = new Map(held.items.map((item) => [item.key, item]))
  const news = fresh.filter((item): item is CardItem => {
    const drawn = was.get(item.key)
    return (
      comes(item) &&
      (!drawn || (held.came.has(item.key) && partOf(drawn) !== partOf(item)))
    )
  })
  if (news.length === 0) return held
  const parts = [...new Set(fresh.flatMap((item) => partOf(item) ?? []))]
  const came = new Set(held.came)
  let next = held.items
  // A row put in now stands where the drawn one it follows does.
  const stands = new Map<string | undefined, string | undefined>()
  const drawnAt = (key: string | undefined) =>
    stands.has(key) ? stands.get(key) : key
  for (const item of news) {
    const at = next.findIndex(({ key }) => key === item.key)
    if (at >= 0 && !below(drawnAt(next[at - 1]?.key))) continue
    // The open Task's Panes come and go with its card, as one block.
    const block = item.open ? fresh.filter(blockRow) : []
    const moving = new Set([item, ...block].map(({ key }) => key))
    const rest = next.filter(({ key }) => !moving.has(key))
    const after = endOf(rest, parts, cardPart(item))
    const edge = drawnAt(rest[after]?.key)
    if (!below(edge)) continue
    const heading = fresh
      .slice(0, fresh.indexOf(item))
      .filter(
        (one) =>
          one.region === item.region &&
          heads(one) &&
          !rest.some(({ key }) => key === one.key)
      )
    const put = [...heading, item, ...block]
    next = rest.toSpliced(after + 1, 0, ...put)
    for (const { key } of put) stands.set(key, edge)
    came.add(item.key)
  }
  return stands.size > 0 ? { items: next, came } : held
}

/** Whether `item` is a row of the open Task's block under its card. */
const blockRow = (item: Item) => item.kind === "piece" && inBlock(item)

const cardPart = (item: CardItem) => `${item.region} ${item.block}`

/** The part of the list `item` is of: a card's, in its region; a head is
 * one of its own, before its cards. None for a row under either. */
const partOf = (item: Item): string | undefined =>
  item.kind === "card" ? cardPart(item) : heads(item) ? item.key : undefined

/** The place in `drawn` of the last row of `part`, with the rows under its
 * last card and those held after it whose part is no more; else of the
 * last drawn of those before it in `parts`; -1 for none. */
function endOf(
  drawn: readonly Item[],
  parts: readonly string[],
  part: string
): number {
  let at = -1
  for (let of = parts.indexOf(part); of >= 0 && at < 0; of -= 1)
    at = drawn.findLastIndex((one) => partOf(one) === parts[of])
  if (at < 0) return at
  const follows = (one: Item, above: Item) =>
    (one.kind === "card" && !parts.includes(cardPart(one))) ||
    (one.region === above.region &&
      (one.kind === "card" ? one.entry.child?.under === true : !heads(one)))
  while (at + 1 < drawn.length && follows(drawn[at + 1]!, drawn[at]!)) at += 1
  return at
}
