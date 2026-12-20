/**
 * Where a tab an Agent opened goes (ADR 0029, decision 4; ADR 0132,
 * slice 2): beside its Thread, in a browser left or right of the Thread's
 * Pane that shows it already, else in the browser of the column right of
 * it, or a new one there (#4363); with the Thread not shown, in its
 * Project's browser the Person was in last, or a new one. The Person's
 * Pane keeps the focus. It is a machine's tab, which the Pane watches;
 * a tab an extension asks for goes by the same rule, with no Thread. A
 * phone shows one Pane: there one browser watches its Project's machine
 * tabs, and comes to the front.
 */
import type { ProjectId } from "@banda/contract"
import type { Beside, WindowApi } from "@banda/ui/module"
import { paneOf, type PaneState } from "@banda/ui/pane"
import { browserPane } from "./BrowserPane"
import {
  frontHolder,
  type Holder,
  holderOf,
  holdersOf,
  watchHolders,
} from "./pages"
import {
  type BrowserArgs,
  browserAt,
  browserWatching,
  type KeptArgs,
  readArgs,
  type Watched,
  watchingAt,
} from "./tabs"
import { watchLists } from "./threads"

/** The browser Panes among `panes`, by their first tab's page: of
 * `project` alone, where it is said, as a machine's tab is its Project's. */
function browsersIn(
  panes: readonly PaneState[] | null,
  project?: ProjectId
): Holder[] {
  return (panes ?? []).flatMap((pane) => {
    const tab =
      pane.kind === browserPane.kind && readArgs(pane.args as KeptArgs).tabs[0]
    const holder = tab && holderOf(tab.id)
    return holder && (!project || holder.project === project) ? [holder] : []
  })
}

/**
 * The browser Pane beside the Thread of `agent` (#4363), by where the
 * window found it, `at` (`WindowApi.beside`): where a workspace shows the
 * Thread, a neighbour of its Pane, left or right, that shows the machine's
 * tab `tab`, as the Person sees it there; else the one in the column right
 * of it, where a tab goes; else none, for a new one there. With the Thread
 * not shown, `project`'s browser the Person was in last. Of `project`
 * alone, where it is said: a machine's tab is its Project's. And where
 * that is, as a tab waits for a Pane opened there (#4584).
 */
function browserBeside(
  at: Beside | null,
  agent: string | undefined,
  project?: ProjectId,
  tab?: number
): { holder?: Holder; key: string } {
  if (!at?.right) {
    const front = project ?? at?.project
    return { holder: frontHolder(front), key: `front:${front ?? ""}` }
  }
  const right = browsersIn(at.right, project)
  const left = browsersIn(at.left, project)
  const shown =
    tab === undefined
      ? undefined
      : [...right, ...left].find((each) => shows(each, tab))
  return { holder: shown ?? right[0], key: `beside:${agent}` }
}

/** How `placeBeside` places a tab. */
type How = { project?: ProjectId; own?: boolean; tab?: number }

/**
 * Puts a tab beside the Thread of `agent`: `into` adds it to the browser
 * Pane there (`browserBeside`), else a new Pane opens with `fresh`. Where
 * the Pane opened there before is not drawn yet, `into` waits for it and
 * runs as it is (#4294, #4554, #4584).
 * `own`, it is always a new Pane, with the focus, as on a phone, which
 * shows one Pane.
 */
export function placeBeside(
  window: WindowApi,
  agent: string | undefined,
  into: Into,
  fresh: BrowserArgs,
  how: How = {}
): void {
  place(window, agent, into, fresh, how, false)
}

/** `placeBeside`; `last` for a tab placed again, which waits no more
 * after (#4584). */
function place(
  window: WindowApi,
  agent: string | undefined,
  into: Into,
  fresh: BrowserArgs,
  how: How,
  last: boolean
): void {
  const { project, own = false, tab } = how
  const at = agent ? window.beside(agent) : null
  const where = own ? undefined : browserBeside(at, agent, project, tab)
  if (where?.holder) return into(where.holder)
  const waiting = where && undrawn.get(window)?.get(where.key)
  if (waiting) {
    const again = last
      ? undefined
      : () => place(window, agent, into, fresh, how, true)
    return void waiting.waiters.push({ into, again })
  }
  const first = fresh.tabs[0]?.id
  if (where && first) coming(window, where.key, first)
  window.open(paneOf(browserPane, fresh), project ?? at?.project, {
    focus: own,
    ...(agent ? { beside: agent } : {}),
  })
}

/**
 * Opens a tab at `url` an extension asks for, where `placeBeside` puts
 * one with no Thread: in the browser the Person was in last, else a new
 * one, which the tabs asked for meanwhile wait for (#4554). The tab's ID,
 * which it keeps wherever it goes.
 */
export function openFromExtension(window: WindowApi, url: string): string {
  const args = browserAt(url)
  const id = args.tabs[0].id
  const into = (holder: Holder) => void holder.open(url, { id })
  placeBeside(window, undefined, into, args)
  return id
}

/** How long a Pane `placeBeside` opened is waited for: long past a slow
 * draw, as after a reload, so a Pane drawn late gets no twin; one the
 * window drew not by then it never draws, as where it refused it. */
const COMING_FOR = 10_000

/** What a tab placed beside a Thread does with the Pane it goes into. */
type Into = (holder: Holder) => void

/** A tab that waits for a Pane: what it does with it, and how it is
 * placed again where the Pane never comes. */
type Waiter = { into: Into; again?: () => void }

/** A Pane waited for: the tabs that wait, and how to stop waiting. */
type Wait = { waiters: Waiter[]; end: () => void }

/** The Panes `placeBeside` opened that each window draws not yet, by
 * where they go, `browserBeside`'s key (#4584). */
const undrawn = new WeakMap<WindowApi, Map<string, Wait>>()

/** Waits for the Pane opened in `window` for `key` whose first tab is
 * `first`: as the tab is held, its holder takes the tabs that came for it
 * meanwhile; where it is not by `COMING_FOR`, each is placed again, as
 * its `again` says. Once: a holder that comes as another is told of comes
 * no more. */
function coming(window: WindowApi, key: string, first: string): void {
  const waits = undrawn.get(window) ?? new Map<string, Wait>()
  undrawn.set(window, waits)
  const wait: Wait = { waiters: [], end: () => settle(() => {}) }
  const settle = (each: (waiter: Waiter) => void) => {
    stop()
    clearTimeout(late)
    if (waits.get(key) === wait) waits.delete(key)
    for (const waiter of wait.waiters.splice(0)) each(waiter)
  }
  const stop = watchHolders(() => {
    const holder = holderOf(first)
    if (holder) settle(({ into }) => into(holder))
  })
  const late = setTimeout(() => settle(({ again }) => again?.()), COMING_FOR)
  waits.set(key, wait)
}

/** Stops every wait of `window` for a Pane: its tabs go nowhere, as the
 * module that placed them stops (#4584). */
export function forgetWaits(window: WindowApi): void {
  for (const wait of undrawn.get(window)?.values() ?? []) wait.end()
  undrawn.delete(window)
}

/** Whether `holder` shows the machine's tab `tab` now, as its shown tab. */
function shows(holder: Holder, tab: number): boolean {
  const args = holder.args()
  return args.tabs[args.shown]?.machine === tab
}

/** Whether the browser Pane beside the Thread of `agent` shows the
 * machine's tab `tab` now: its docked tab's Watch has nothing to open then
 * (#4363). A Thread the window lists not yet, as before its list comes
 * after a reload, has none beside it. */
export function watchedBeside(
  window: WindowApi,
  agent: string | undefined,
  project: ProjectId,
  tab: number
): boolean {
  const holder =
    agent && browserBeside(window.beside(agent), agent, project, tab).holder
  return !!holder && shows(holder, tab)
}

/** Calls `listener` as what `watchedBeside` reads of the module's
 * window may change: a browser Pane; the window as it comes or goes, its
 * Tiling as a Pane opens or moves (#4369), and its lists as a Thread is
 * listed after a reload (#4587). Returns how to stop. */
export function hearBeside(listener: () => void): () => void {
  const stops = [watchLists(listener), watchHolders(listener)]
  return () => {
    for (const stop of stops) stop()
  }
}

/** The browser Pane of `project` a phone shows the machine's tab `tab`
 * in: one that holds it, else one that watches any tab of the machine. */
function phonePane(project: ProjectId, tab: number): Holder | undefined {
  const holders = holdersOf(project)
  return (
    holders.find((holder) => watchingAt(holder.args(), tab) >= 0) ??
    holders.find((holder) =>
      holder.args().tabs.some((each) => each.machine !== undefined)
    )
  )
}

/**
 * Shows the machine's tabs `tabs` of `project`, each last seen at its
 * `url`, beside the Thread `thread`, whose Agent opened them, all in one
 * Pane: the one beside it, or one new Pane, which shows the last of them
 * (#4292): `browserBeside` (#4363). `own`, as on a phone, they take the whole screen: in the
 * browser that watches the Project's machine tabs already, brought to the
 * front, and in a new one only when there is none.
 */
export function watchBeside(
  window: WindowApi,
  {
    project,
    thread,
    tabs,
  }: { project: ProjectId; thread: string; tabs: readonly Watched[] },
  own: boolean
): void {
  const last = tabs.at(-1)
  if (!last) return
  const there = own && phonePane(project, last.tab)
  if (there) {
    there.front()
    for (const { tab, url } of tabs) there.watch(tab, url)
    return
  }
  placeBeside(
    window,
    window.items.get()[project]?.find((each) => each.id === thread)?.agent,
    // One it shows already it shows again in its turn, so the last
    // still shows last.
    (holder) => {
      for (const { tab, url } of tabs) holder.watch(tab, url)
    },
    browserWatching(tabs),
    // Into a neighbour that shows the last already, as the Person sees it.
    { project, own, tab: last.tab }
  )
}
