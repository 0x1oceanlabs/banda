/**
 * The card's geometry and visibility (ADR 0188). A hidden Pane stays
 * mounted and its Tile stops drawing (ADR 0088, decision 4).
 */
import { remInPx } from "@banda/ui/lib/borders"
import { boxOf } from "@banda/ui/lib/tile"
import { AGENT_LEAST, type CardRoom, PANEL_LEAST, TILE_LEAST } from "./card"
import type { Entry } from "./model"

/**
 * The `card` was drawn (ADR 0188): each of its Tiles shows,
 * but one kept drawn behind another tab, which is hidden,
 * and all of them while the card is not `shown`, as the list lies across
 * it or the overview over it: a page in the window's layer then waits out
 * of sight (#4402).
 * Nothing slides there, so none is moving.
 */
export function drawnCard(card: HTMLElement, shown: boolean): void {
  // Each Tile is its place's one child: nothing inside a Pane is looked at.
  for (const place of card.children) {
    const tile = place.firstElementChild
    if (tile instanceof HTMLElement && tile.matches("section[data-tile]"))
      boxOf(tile)?.configure(
        shown && !place.hasAttribute("hidden") ? "shown" : "hidden"
      )
  }
}

/** Whether the card shows the Tile of the entry `id` now: it draws every
 * Pane, and hides all but those it shows. */
export function inCard(id: string): boolean {
  const tile = document.querySelector<HTMLElement>(
    `section[data-tile="${CSS.escape(id)}"]`
  )
  return tile !== null && !tile.closest("[hidden]")
}

/** Whether the new window's card draws two sides now, the Thread's and
 * the panel's: only there is a side given the card whole (#3315). */
export function cardSides(): boolean {
  return document.querySelector(CARD_SIDES) !== null
}
const CARD_SIDES = "[data-next-card][data-card-sides]"

/** The last link in a chat followed (`pane.follow`): whether a Pane is
 * the one it went to, which may not stand yet, and how many were so far.
 * The new window's card reads it as its lead changes: that Pane, drawn as
 * its lead, has the way back in its head (#4264). */
export type Followed = { to?: (entry: Entry) => boolean; follows: number }
let followed: Followed = { follows: 0 }

/** A link in a chat went to the Pane `to` says. */
export function cardFollows(to: (entry: Entry) => boolean): void {
  followed = { to, follows: followed.follows + 1 }
}

/** The last link followed. */
export function cardFollowed(): Followed {
  return followed
}

/** The lead of the Group the new window's card showed before the one it
 * shows, which `group.before` goes back to (`next/before.ts`); none
 * where there is none, or no card. */
export function cardBefore(): string | undefined {
  const card = document.querySelector<HTMLElement>("[data-next-card]")
  return card?.dataset.before || undefined
}

/** Whether the overview or the drawer lies over the new window's card,
 * which then takes no key. */
export function cardCovered(): boolean {
  return document.querySelector("[data-next-card][inert]") !== null
}

/** The new window's card as it draws its two sides now, the Agent's
 * column its first track: none where the Person sees no border between
 * them, one side whole, a Pane zoomed or the overview over them. */
export function cardRoom(): CardRoom | undefined {
  const card = document.querySelector(`${CARD_SIDES}:not([inert])`)
  const scale = card?.clientWidth
  if (!card || !scale) return undefined
  const tracks = getComputedStyle(card).gridTemplateColumns.split(" ")
  const track = parseFloat(tracks[0])
  if (tracks.length !== 2 || !Number.isFinite(track)) return undefined
  const rem = remInPx() / scale
  return {
    share: track / scale,
    least: AGENT_LEAST * rem,
    most: 1 - PANEL_LEAST * rem,
    scale,
  }
}

/** The split panel's two tiles as the card draws them now (#4201): the
 * upper tile's share of the two tiles' bodies, which the line between
 * them divides, the least and the most it can have, and how many pixels
 * the two are. None where
 * the panel is not in two, or the card has no border to drag. */
export function tileRoom(): CardRoom | undefined {
  const card = document.querySelector(`${CARD_SIDES}:not([inert])`)
  if (!card) return undefined
  const rows = getComputedStyle(card).gridTemplateRows.split(" ")
  const [, upper, , lower] = rows.map(parseFloat)
  const scale = upper + lower
  if (rows.length !== 4 || !(scale > 0)) return undefined
  const least = (TILE_LEAST * remInPx()) / scale
  // No room for the two at their least: no line to move.
  if (2 * least >= 1) return undefined
  return {
    share: upper / scale,
    least,
    most: 1 - least,
    scale,
  }
}

/** What brings back the place beside a Pane a hand closed last in the
 * card, as the Task details' tab (the kit's `Aside`; #5717): none while
 * nothing was, or a Pane was closed after it. The card says it as it
 * draws, and `pane.reopen` runs it before it asks the engine for a Pane. */
let asideBack: (() => void) | undefined

/** The card closed its place beside a Pane, which `back` brings back; or,
 * with none, it has none to bring back. */
export function cardClosedAside(back: (() => void) | undefined): void {
  asideBack = back
}

/** What brings back the place the card closed last, if that is next. */
export function cardAsideBack(): (() => void) | undefined {
  return asideBack
}
