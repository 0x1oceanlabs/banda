/**
 * Which browser Pane holds each tab, and which the Person was in last. It
 * knows no page, so it serves any client: `placing.ts` asks it where a
 * machine's tab goes, on a phone too, and `pages.ts` whose Pane takes what
 * a page opens, and whether a page may go.
 */
import type { ProjectId } from "@banda/contract"
import type { BrowserArgs } from "./tabs"

/** Where and as what a Pane opens a tab: beside the tab `from` when a
 * page of its tabs opened it, behind it when in the `background`. */
export type Opening = {
  from?: string
  background?: boolean
  /** The ID the tab takes, as an extension was told it already (#4554). */
  id?: string
}

/** What a browser Pane does with its tabs when a page or an extension
 * asks, or a machine's tab is to be watched. */
export type Holder = {
  /** The Project of its Pane. */
  project: ProjectId
  /** Opens a tab at `url`, as `how` says; the tab's ID. */
  open: (url: string, how?: Opening) => string
  /** Shows the machine's tab `machine`, last seen at `url`: the tab that
   * watches it, or a new one (ADR 0132, decision 6). */
  watch: (machine: number, url?: string) => void
  show: (id: string) => void
  close: (id: string) => void
  /** Shows the local file `path` the tab `id` downloads in Banda, where
   * something does, and the tab goes back to what it showed; whether it
   * did. */
  file: (path: string, id: string) => boolean
  /** The tab `id` goes back to what it showed, as an address it was given
   * showed nothing in it (#2763, #3366). */
  back: (id: string) => void
  /** Its tabs now, and which one shows. */
  args: () => BrowserArgs
  /** Gives its Pane the focus, where a workspace shows it: on a phone,
   * which shows one Pane, that brings it to the front. */
  front: () => void
}

/** The browser Pane that holds each tab now, by the tab's ID. */
const held = new Map<string, Holder>()

/** The Pane of `holder` holds the tabs `ids`, shown or not; returns how to
 * let go. One another Pane took since stays that Pane's. */
export function hold(ids: readonly string[], holder: Holder): () => void {
  for (const id of ids) held.set(id, holder)
  holdersChanged()
  return () => {
    for (const id of ids) if (held.get(id) === holder) held.delete(id)
    holdersChanged()
  }
}

const holdersHeard = new Set<() => void>()

/** Calls `listener` as a browser Pane comes, goes, or shows another of
 * its tabs; returns how to stop. */
export function watchHolders(listener: () => void): () => void {
  holdersHeard.add(listener)
  return () => void holdersHeard.delete(listener)
}

/** A browser Pane came, went, or shows another tab: a Pane says the
 * last itself, as it is drawn so. */
export function holdersChanged(): void {
  for (const listener of [...holdersHeard]) listener()
}

/** The browser Panes of `project` that hold a tab now, the one the
 * Person was in last first. */
export function holdersOf(project: ProjectId): Holder[] {
  const holding = [...new Set(held.values())].filter(
    (holder) => holder.project === project
  )
  const front = fronts.findLast((holder) => holding.includes(holder))
  return front
    ? [front, ...holding.filter((holder) => holder !== front)]
    : holding
}

/** The browser Pane that holds the tab of `id`, if one does. */
export function holderOf(id: string): Holder | undefined {
  return held.get(id)
}

/** The browser Panes the Person was in, the last one last. */
let fronts: Holder[] = []

/** `holder`'s Pane has the focus. */
export function toFront(holder: Holder): void {
  const holding = new Set(held.values())
  fronts = [...fronts.filter((h) => h !== holder && holding.has(h)), holder]
}

/** The browser Pane of `project`, or of any Project, the Person was in last,
 * else the last that holds a tab; none without one. */
export function frontHolder(project?: ProjectId): Holder | undefined {
  const holding = new Set(held.values())
  const fits = (h: Holder) =>
    holding.has(h) && (!project || h.project === project)
  return fronts.findLast(fits) ?? [...holding].findLast(fits)
}
