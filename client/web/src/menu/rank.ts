/**
 * Which rows of the Banda menu fit the words, in which order, and which
 * of them Enter takes (ADR 0017, decision 5): the one place that ranks.
 */
import type { MenuRow } from "@banda/ui/module"
import { addsHome } from "./add"
import type { Choice } from "./menu"

/** What a source that offers its rows used most (`Source.used`) shows
 * before a word is typed: as many as are usual, those that weigh more
 * first, and the kept ones always, each in its place among the rest. One
 * there by its use alone never leads: Enter in the empty menu does what is
 * usual. */
export function mostUsed(
  rows: readonly MenuRow[],
  weight: (id: string) => number
): MenuRow[] {
  const ranked = rows
    .filter((row) => row.usual || weight(row.id) > 0)
    .toSorted((a, b) => weight(b.id) - weight(a.id))
  const lead =
    rows.find((row) => row.usual === "first") ?? ranked.find((row) => row.usual)
  const usual = rows.filter((row) => row.usual).length
  const kept = (row: MenuRow) => row === lead || row.usual === "kept"
  const room = usual - ranked.filter(kept).length
  const others = new Set(ranked.filter((row) => !kept(row)).slice(0, room))
  const shown = ranked.filter((row) => kept(row) || others.has(row))
  return lead ? [lead, ...shown.filter((row) => row !== lead)] : shown
}

/**
 * The things that fit every word of `query`, the best first: a text that
 * is the query, then one that starts with it or, of two words, ends with
 * it, as "New browser" with "browser", then one with a word that starts
 * with it, then one that holds every word. The first text counts
 * most; among equals the one that weighs more, then the list's order.
 */
export function ranked<Thing>(
  things: readonly Thing[],
  query: string,
  texts: (thing: Thing) => string[],
  weight: (thing: Thing) => number = () => 0
): Thing[] {
  const lower = query.toLowerCase()
  const words = lower.split(/\s+/).filter(Boolean)
  const rank = (thing: Thing) => {
    let best: number | undefined
    texts(thing).forEach((text, place) => {
      const found = rankOf(text.toLowerCase(), lower, words)
      if (found === undefined) return
      const score = found + place * 4
      if (best === undefined || score < best) best = score
    })
    return best
  }
  return things
    .flatMap((thing, order) => {
      const found = rank(thing)
      return found === undefined
        ? []
        : [{ thing, order, rank: found, weight: weight(thing) }]
    })
    .sort((a, b) => a.rank - b.rank || b.weight - a.weight || a.order - b.order)
    .map((found) => found.thing)
}

/** Whether `text` is two words, its articles aside. */
const isShort = (text: string) =>
  text.split(" ").filter((word) => !ARTICLES.has(word)).length === 2
const ARTICLES = new Set(["the", "a", "an"])

/** Whether one of `texts` fits `query`, as `ranked` has it. */
export function fits(texts: readonly string[], query: string): boolean {
  const lower = query.toLowerCase()
  const words = lower.split(/\s+/).filter(Boolean)
  return texts.some(
    (text) => rankOf(text.toLowerCase(), lower, words) !== undefined
  )
}

function rankOf(
  text: string,
  query: string,
  words: string[]
): number | undefined {
  if (text === query) return 0
  if (text.startsWith(query)) return 1
  if (text.endsWith(` ${query}`) && isShort(text)) return 1
  if (text.includes(` ${query}`) || text.includes(`.${query}`)) return 2
  if (words.every((word) => text.includes(word))) return 3
  return undefined
}

/** The row the Person is at: its place in the list and, once the arrows or
 * the pointer took it, its id. */
export type Picked = { index: number; id?: string }

/** The list's first row, which no one picked. */
export const FIRST: Picked = { index: 0 }

/** Whether only the arrows or a click choose `row` (`MenuRow.byHand`), as
 * the one that makes the whole home folder a Project. */
export function isByHand(row: Choice): boolean {
  return (row.kind === "found" && row.row.byHand === true) || addsHome(row)
}

/** The place of the row Enter does, -1 for none: the row picked, wherever
 * the rows found later put it, or the one now in its place. One
 * chosen by hand alone must be the very row picked, as what the sources
 * find later can put it where another was. Where that is the home folder's,
 * the first folder in it is chosen in its place. */
export function chosenAt(rows: readonly Choice[], picked: Picked): number {
  const named =
    picked.id === undefined ? -1 : rows.findIndex(({ id }) => id === picked.id)
  const at = named >= 0 ? named : Math.min(picked.index, rows.length - 1)
  const row = rows[at]
  if (!row || !isByHand(row) || row.id === picked.id) return at
  return addsHome(row)
    ? rows.findIndex((one) => one.kind === "folder" && !one.up)
    : -1
}
