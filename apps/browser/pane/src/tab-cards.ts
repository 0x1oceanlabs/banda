/**
 * The cards of a Task's machine tabs, docked on its composer (ADR 0132,
 * #2030): which of its Project's machine tabs are the Task's, how each
 * stands, what it says and what the Person can do with it, and which
 * show while the rest fold into one line. Pure, so plain tests cover it;
 * `TabCards.tsx` draws it.
 */
import type { SeenTab } from "@banda/contract/browser"
import { siteOf } from "./desktop"

/** The Task the cards are of. */
export type Task = {
  /** Its Thread, by its id. */
  thread: string
  /** Its Agent, by its id. */
  agent: string
  /** Whether a turn of it runs now. */
  running: boolean
}

/**
 * How a tab stands for its Task: handed to the Person; its Agent asks
 * the Person for the page's site; the Person stopped its Agent there;
 * its Agent drives it, while its turn runs; or none of them, as once
 * that turn ended.
 */
export type Standing = "handed" | "asks" | "stopped" | "drives" | "idle"

/** What the Person can do from a card: `watch` shows the tab, and the
 * rest are named as the engine's acts are. */
export type Act =
  "watch" | "stop" | "let-drive" | "hand-back" | "deny" | "always" | "once"

/** One tab's card. */
export type Card = {
  tab: SeenTab
  standing: Standing
  /** Its first line: the page's title, its address while it has none,
   * or what is the Person's to do in a tab handed to them. */
  title: string
  /** The page's site. */
  site: string
  /** How it stands, in words, after the machine and the site: the step
   * its Agent takes, "Stopped"; none while there is nothing to say. */
  words?: string
  /** What the Person can do, in the order it is drawn. */
  acts: readonly Act[]
}

/**
 * The tabs among `tabs`, a Project's machine tabs, that are the Task's
 * of `agent`: those its Agent's call came to last, was stopped in, or
 * handed to the Person. One the Person opened themselves, or that
 * another Task drives now, is not.
 */
export function taskTabs(
  tabs: readonly SeenTab[],
  agent: string
): readonly SeenTab[] {
  return tabs.filter(
    (tab) =>
      tab.driving?.agent === agent ||
      tab.stopped === agent ||
      tab.handed?.agent === agent
  )
}

/** An address as a card's first line: without its scheme. */
const shortened = (url: string) => url.replace(/^https?:\/\//, "")

/** The card of `tab`, one of the tabs of `task`; with `asking` false,
 * it draws no Question, which another of the Task's cards draws. */
export function cardOf(tab: SeenTab, task: Task, asking = true): Card {
  const site = siteOf(tab.url)
  const page = tab.title || shortened(tab.url) || "New Tab"
  const card = { tab, site, title: page }
  if (tab.handed?.agent === task.agent)
    return {
      ...card,
      standing: "handed",
      title: tab.handed.why,
      words: "Your turn",
      acts: ["watch", "hand-back"],
    }
  if (asking && tab.asks !== undefined && tab.question?.thread === task.thread)
    return {
      ...card,
      standing: "asks",
      site: tab.asks,
      words: "Asks you",
      acts: ["deny", "always", "once"],
    }
  if (tab.stopped === task.agent)
    return {
      ...card,
      standing: "stopped",
      words: "Stopped",
      acts: ["let-drive", "watch"],
    }
  if (task.running && tab.here && tab.driving?.agent === task.agent)
    return {
      ...card,
      standing: "drives",
      words: tab.driving.step,
      acts: ["stop", "watch"],
    }
  return { ...card, standing: "idle", acts: ["watch"] }
}

/** Whether a card waits for the Person: it is ringed, and always shown. */
export const waits = (card: Card): boolean =>
  card.standing === "handed" ||
  card.standing === "asks" ||
  card.standing === "stopped"

/** How many cards show before the rest fold. */
export const SHOWN = 2

/**
 * The cards of `task` among `tabs`, a Project's machine tabs: `shown`,
 * those that wait for the Person first and each of them, then others up
 * to `SHOWN` cards in all, the tab its Agent is in now first, then the
 * tab opened last (#4257); and `more`, the rest, which fold into one line.
 * A Question asked on many tabs is one card, the first tab's: the others
 * are plain cards (#2779).
 */
export function cardsOf(
  tabs: readonly SeenTab[],
  task: Task
): { shown: readonly Card[]; more: readonly Card[] } {
  const asked = new Set<string>()
  const cards = taskTabs(tabs, task.agent).map((tab) => {
    const ask = tab.question?.ask
    const card = cardOf(tab, task, ask === undefined || !asked.has(ask))
    if (ask !== undefined && card.standing === "asks") asked.add(ask)
    return card
  })
  const first = cards.filter(waits)
  const rest = cards.filter((card) => !waits(card)).reverse()
  rest.sort((one, other) => Number(!!other.tab.here) - Number(!!one.tab.here))
  const room = Math.max(SHOWN - first.length, 0)
  return { shown: [...first, ...rest.slice(0, room)], more: rest.slice(room) }
}

/** The line the folded cards are: "2 more tabs on arc". */
export const moreWords = (count: number, machine: string): string =>
  `${count} more ${count === 1 ? "tab" : "tabs"} on ${machine}`

/** What the card of a site's Question asks, after "Asks you". */
export const askWords = (site: string, machine: string): string =>
  `Let this Task use ${site} on ${machine}?`

/** What the card of a site's Question says under it, of how long each
 * answer holds. */
export const askNote = (machine: string): string =>
  `Once is for this Task, until Banda restarts. Always and Deny are for every Agent on ${machine}.`
