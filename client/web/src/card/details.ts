/**
 * The Task details' tab among the side panel's (#5717): a tab as any
 * other, which closes, is carried and comes back, though no Pane stands
 * behind it: the Agent's Thread draws its details in the card's place
 * (the kit's `Aside`). Where it stands among the Panes' tabs is
 * the Thread's to keep, with whether they show; the card says it. Pure:
 * the card asks the moves (`next/Card.tsx`).
 */
import type { TabSpot } from "../tiling/card"

/** What the details' tab is carried by: no Pane has this id. */
export const DETAILS_TAB = "details"

/** The details' tab as its row draws it. */
export type DetailsTab = {
  /** It is in front: the details show under the row. */
  front: boolean
  /** It stands before the `at`th of the row's Panes; past the last, last. */
  at: number
  /** Brings it in front, as its click does; or puts it back, as another
   * tab's click does. */
  ask: (front: boolean) => void
  /** Its ×. None where it is no tab to close: with room for one side
   * only, it stands after the Thread's own, as that one does. */
  close?: () => void
}

/** Where the Person carried the details' tab: before the Pane `before`,
 * which was the `at`th of the row's then; with none, after the last. */
export type DetailsSpot = { at: number; before?: string }

/** The spot before the `at`th of `panes`, the row's Panes by their ids. */
export const spotBefore = (
  panes: readonly string[],
  at: number
): DetailsSpot => {
  const before = panes.at(at)
  return before === undefined ? { at } : { at, before }
}

/** Where the details' tab stands among `panes`, the row's Panes by their
 * ids: first, until the Person carried it elsewhere; then before the Pane
 * it was put before, whatever came, went or moved before that one; and
 * with that Pane gone, where it stood, never past the last. */
export function detailsAt(
  spot: DetailsSpot | undefined,
  panes: readonly string[]
): number {
  const found = spot?.before === undefined ? -1 : panes.indexOf(spot.before)
  return found < 0 ? Math.max(0, Math.min(spot?.at ?? 0, panes.length)) : found
}

/** A spot as its Thread kept it for the card (the kit's `AsideSwitch`):
 * read as a stranger's, so one it cannot read is none. */
export function spotKept(kept: unknown): DetailsSpot | undefined {
  if (typeof kept !== "object" || kept === null) return undefined
  const { at, before } = kept as { at?: unknown; before?: unknown }
  if (typeof at !== "number" || !Number.isInteger(at) || at < 0)
    return undefined
  return typeof before === "string" ? { at, before } : { at }
}

/**
 * A tab let go in the card whose upper row holds the details' tab, at
 * `details` among `panes`, the row's Panes by their ids. `entry` is the
 * Pane carried, or `DETAILS_TAB`; `spot` where the hand left it, counted
 * among the row's other tabs, the details' among them. Says where the
 * details' tab stands after, if that changes or may, so it stays beside
 * the neighbours it had; and where the Pane goes, counted among the
 * Panes alone, which the engine is asked. The details' own tab let go
 * outside its row stays where it was, and asks the engine nothing.
 */
export function tabDropped(
  panes: readonly string[],
  details: number,
  entry: string,
  spot: TabSpot
): { details?: DetailsSpot; to?: TabSpot } {
  const at = typeof spot === "object" && spot.tile === 0 ? spot.at : undefined
  if (entry === DETAILS_TAB)
    return at === undefined ? {} : { details: spotBefore(panes, at) }
  // The row with the Pane carried lifted out, the details' tab among
  // the rest where it stood.
  const from = panes.indexOf(entry)
  const rest = panes
    .filter((id) => id !== entry)
    .toSpliced(details - (from >= 0 && from < details ? 1 : 0), 0, DETAILS_TAB)
  const row = at === undefined ? rest : rest.toSpliced(at, 0, entry)
  const after = row.filter((id) => id !== DETAILS_TAB)
  return {
    details: spotBefore(after, row.indexOf(DETAILS_TAB)),
    to: at === undefined ? spot : { tile: 0, at: after.indexOf(entry) },
  }
}

/** What a Group closed last, as one word to tell two apart by; none
 * closed, the empty word. */
export const closedKey = (
  closed: { group: unknown; kind: string; args: unknown } | undefined
): string =>
  closed ? JSON.stringify([closed.group, closed.kind, closed.args]) : ""

/** Whether the details' tab a hand closed is what the key that brings a
 * Pane back brings back first: `shut` is the word of what the Group had
 * closed last as the tab was closed, none while it was not; `now` the
 * word of what it closed last now. A Pane closed after the tab goes
 * before it. */
export const comesBackFirst = (shut: string | undefined, now: string) =>
  shut !== undefined && (now === "" || now === shut)
