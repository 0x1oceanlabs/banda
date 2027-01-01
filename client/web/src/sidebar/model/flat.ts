/**
 * The sidebar list as one flat list, keyed (ADR 0098, decisions 3–6),
 * with the parts' heads and the groups' headers as items in it: a card
 * that changes part keeps its node and its Mark, so its change plays as
 * news, and React moves the rows by their keys. Each item says the region
 * it is in, which a screen reader names and a test finds: each group's
 * header with what follows it, on the other machine it is on; else each
 * place's cards with their heads, the divider above Open and what a cut
 * list leaves out, Your turn and Open together as the Person's Threads;
 * and inbox zero, or a tab with nothing in it, alone. It lays out what
 * `inbox.ts` laid out and moves nothing. Pure, so plain tests cover it.
 */
import { NO_PROJECT } from "@banda/ui/lib/projects"
import { STAND_WORDS, type Stand } from "@banda/ui/status"
import { type Block, type Entry, PANES } from "./inbox"
import { sectionKey } from "./sections"
import { paneKey, type PaneRow } from "./panes"
import { itemKey } from "./rows"

/** A block that is not cards. */
const PANES_REGION = `region:${PANES}`

/** Whether `item` is of the section that closes the list, "Panes": it
 * stands under every machine's part, and is no machine's. */
export const closes = (item: Item): boolean => item.region === PANES_REGION

export type Piece =
  | Exclude<Block, { kind: "rows" }>
  /** One open Pane: in the section "Panes", or `under` its Task's card,
   * in sections in one block with it. */
  | { kind: "pane"; key: string; pane: PaneRow; under?: true | "block" }

/** One item of the list, in its region: a card, or a piece. */
export type Item = {
  key: string
  /** Its region's key, which stays its own while the items in it come
   * and go: its place's, its group's, or its one piece's. A gap parts one
   * region from the next. */
  region: string
  /** What its region is called; none for inbox zero or an empty tab,
   * which say what they are in words. */
  place?: string
  /** The other machine whose Project's group it is in, which goes under
   * that machine's label. */
  host?: string
} & (
  | {
      kind: "card"
      /** The part it is drawn in, and that part's place. */
      block: string
      stand: Stand
      entry: Entry
      /** The Panes of its Task's Group, which its card draws as icons;
       * none for the Task in focus, whose Panes are rows under it. */
      panes?: PaneRow[]
      /** In sections, its Task is the one in focus: it and its Panes are
       * one block (#2742, row 8), and it says whether they are `folded`
       * where it has any. */
      open?: { folded?: boolean }
    }
  | { kind: "piece"; piece: Piece }
)

/** What each place's region is called: Your turn and Open are one, the
 * Threads that are the Person's. */
const PLACES: Readonly<Record<Stand, string>> = {
  turn: "Tasks",
  open: "Tasks",
  working: STAND_WORDS.working,
  // What waits on a fact is on Working's shelf, after what works (ADR
  // 0168).
  waits_on: STAND_WORDS.working,
  later: STAND_WORDS.later,
  archived: STAND_WORDS.archived,
}

/** Where an item is: its region's key, name and machine. */
type At = Pick<Item, "region" | "place" | "host">

/** Whether `item` is of the open Task's block: its card, and its Panes'
 * rows under it, which are drawn as one. */
export const inBlock = (item: Item | undefined): boolean =>
  item?.kind === "card"
    ? item.open !== undefined
    : item?.piece.kind === "pane" && item.piece.under === "block"

/** Whether `item` is the head of what follows it in its region. */
export const isHead = (item: Item): boolean =>
  item.kind === "piece" &&
  (item.piece.kind === "head" ||
    item.piece.kind === "group" ||
    item.piece.kind === "section")

/** Between two rows of one part, and between two regions, in px. The open
 * Task's block has no gap of its own: a row chosen moves no other. */
export const ROW_GAP = 1
export const REGION_GAP = 4

/** The items of `blocks`, top down, each in its region. */
export function itemsOf(blocks: readonly Block[]): Item[] {
  const items: Item[] = []
  let at: At | undefined
  // Whether the region is a group's, which holds all that follows it.
  let grouped = false
  // The heads and the divider above the cards they stand over.
  let above: Piece[] = []
  const put = (piece: Piece) => {
    if (at) items.push({ kind: "piece", key: piece.key, ...at, piece })
  }
  for (const block of blocks)
    switch (block.kind) {
      case "zero":
      case "empty":
        at = { region: block.key }
        grouped = false
        put(block)
        break
      case "group":
        at = {
          region: block.key,
          place: block.project?.name ?? NO_PROJECT,
          ...(block.summary || block.host === undefined
            ? {}
            : { host: block.host }),
        }
        grouped = true
        put(block)
        break
      case "section":
        // What it holds follows it, as a group's does.
        at = { region: block.key, place: block.label }
        grouped = true
        put(block)
        break
      case "head":
      case "divider":
        if (grouped) put(block)
        else above.push(block)
        break
      case "project":
      case "rows": {
        // Keyed by its place, not by its first block: the Person's
        // Threads stay the same region as Your turn empties, and Later as
        // its first day does, so the cards in it are not drawn anew. A
        // Project that waits for the Person is among them, in Your turn.
        const place = PLACES[block.kind === "rows" ? block.stand : "turn"]
        if (!at || (!grouped && at.place !== place))
          at = { region: `region:${place}`, place }
        above.forEach(put)
        above = []
        if (block.kind === "project") put(block)
        else
          for (const entry of block.rows)
            items.push({
              kind: "card",
              key: itemKey(entry.row),
              ...at,
              block: block.key,
              stand: block.stand,
              entry,
            })
        break
      }
      case "arc":
      case "arc-others":
      case "more":
        put(block)
        break
    }
  return items
}

/** The section "Panes" of `rows`, which closes the list: its head with
 * their count, and each as a stop. None for no rows. Where the list is in
 * sections, it is one of them: its head folds it, and says whether it is
 * `folded`. */
export function panesSection(
  rows: readonly PaneRow[],
  folded?: boolean
): Item[] {
  if (rows.length === 0) return []
  const said = { label: PANES, count: rows.length }
  const head: Piece =
    folded === undefined
      ? { kind: "head", key: "panes:head", ...said }
      : { kind: "section", key: sectionKey("panes"), ...said, folded }
  // A section among the others closes no list (`closes`): Later and the
  // Archive follow it, and under the pointer it keeps its place as they do.
  const region = folded === undefined ? PANES_REGION : head.key
  const at = { region, place: PANES }
  return [
    { kind: "piece", key: head.key, ...at, piece: head },
    ...(folded ? [] : rows).map((pane): Item => ({
      kind: "piece",
      key: paneKey(pane.id),
      ...at,
      piece: { kind: "pane", key: paneKey(pane.id), pane },
    })),
  ]
}

/** `items`, the lines whose keys are in `order` in that order, each in a
 * place one of them had; a key of none is passed over. */
export function inOrder(
  items: readonly Item[],
  order: readonly string[]
): Item[] {
  const asked = new Set(order)
  const lines = new Map(
    items.filter(({ key }) => asked.has(key)).map((item) => [item.key, item])
  )
  const next = order.flatMap((key) => lines.get(key) ?? [])
  return items.map((item) => (lines.has(item.key) ? next.shift()! : item))
}

/** What parts `item` from the one above it, in px. */
export function gapAbove(above: Item | undefined, item: Item): number {
  if (!above) return 0
  if (above.region !== item.region) return REGION_GAP
  // Between the Arcs' lines, as between cards; none under their head.
  if (item.region === sectionKey("arcs"))
    return above.key === item.region ? 0 : ROW_GAP
  // One gap between any two rows, whichever is open: the block's last row
  // may be a Pane's, and a group's parts have no head between them.
  return item.kind === "card" && (above.kind === "card" || inBlock(above))
    ? ROW_GAP
    : 0
}
