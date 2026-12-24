/**
 * A browser Pane's tabs (ADR 0013, decision 3), kept in its args so the
 * Pane comes back as it was: each tab's address and title, and which one
 * shows. Every change here is a new args; the pages follow them.
 */
import { newId } from "@banda/contract"
import { siteOf } from "./address"

/**
 * One page of the browser, by the ID its page is kept under: the
 * Person's, which loads in the window, in their profile.
 *
 * A machine's tab names the tab it watches, `machine`, as `browser.tabs`
 * of the Pane's Project's machine lists it (ADR 0132, decision 1): it
 * runs there, and the Pane draws it from its frames. Its address and
 * title are what the watch said last. One the machine has no more, as
 * after its engine restarted, says it closed.
 */
export type Tab = {
  id: string
  url: string
  title: string
  machine?: number
}

/** The tabs closed on their machine, or that it has no more. */
const over = new Set<string>()

/** The tab `id`, which watched a machine's, has nothing there to watch. */
export const overThere = (id: string) => void over.add(id)

/** The machine's tabs `args` watches that run there still
 * (`PaneKind.running`). */
export const runningThere = ({ tabs }: BrowserArgs): string[] =>
  tabs.flatMap(({ id, machine }) =>
    machine === undefined || over.has(id) ? [] : [`${machine}`]
  )

/** The browser Pane's kind (`BrowserPane.tsx`), by name: who places a tab
 * asks for one with nothing of what draws it. */
export const BROWSER = "browser.browser"

/** A browser Pane's tabs, and which one it shows. */
export type BrowserArgs = { tabs: Tab[]; shown: number }

/** A browser with no tab yet: it opens one, and the Address waits. */
export const NEW_BROWSER: BrowserArgs = { tabs: [], shown: 0 }

/** A tab with nothing in it yet. */
export function blankTab(id: string): Tab {
  return { id, url: "", title: "" }
}

/** A tab that watches the machine's tab `machine`, last seen at `url`. */
export function machineTab(id: string, machine: number, url = ""): Tab {
  return { id, url, title: "", machine }
}

/** Where `args` has a tab that watches the machine's tab `machine`; -1
 * when it has none. */
export function watchingAt(args: BrowserArgs, machine: number): number {
  return args.tabs.findIndex((tab) => tab.machine === machine)
}

/**
 * `args` with `tab` at `at`, or last; it shows unless `background`, and
 * the tab that showed still does then.
 */
export function withTab(
  args: BrowserArgs,
  tab: Tab,
  at = args.tabs.length,
  background = false
): BrowserArgs {
  const tabs = [...args.tabs]
  tabs.splice(at, 0, tab)
  const before = args.tabs[args.shown]
  const shown = background && before ? tabs.indexOf(before) : at
  return { tabs, shown }
}

/**
 * `args` without the tab at `at`; none when it was the last. The tab to
 * its right shows when it showed, else the one to its left.
 */
export function withoutTab(args: BrowserArgs, at: number): BrowserArgs | null {
  const tabs = args.tabs.filter((_, i) => i !== at)
  if (!tabs.length) return null
  const shown =
    at < args.shown || (at === args.shown && at === tabs.length)
      ? args.shown - 1
      : args.shown
  return { tabs, shown }
}

/** `args` showing the tab `by` places from the shown one, round the ends. */
export function stepped(args: BrowserArgs, by: number): BrowserArgs {
  const count = args.tabs.length
  if (!count) return args
  return { ...args, shown: (((args.shown + by) % count) + count) % count }
}

/** `args` showing the tab at `at`; Chrome's Ctrl+9 is always the last. */
export function showing(args: BrowserArgs, at: number): BrowserArgs {
  if (!args.tabs.length) return args
  return { ...args, shown: Math.min(Math.max(at, 0), args.tabs.length - 1) }
}

/** `args` with the tab of `next.id` as `next`; the same args when equal. */
export function withChanged(args: BrowserArgs, next: Tab): BrowserArgs {
  const at = args.tabs.findIndex((tab) => tab.id === next.id)
  const now = args.tabs[at]
  if (!now || (now.url === next.url && now.title === next.title)) return args
  return { ...args, tabs: args.tabs.with(at, next) }
}

/**
 * `args` with the tab `id` back at `was`, the page it showed before an
 * address it was given showed elsewhere, as a file in Files (#2763) or a
 * download (#3366). A tab that showed none is a new tab again, as
 * `fresh`, so its page goes and nothing loads the address again as Banda
 * starts; one the tab `opener`'s page opened goes, and where it showed,
 * its opener shows, as in Chrome.
 */
export function withTabBack(
  args: BrowserArgs,
  id: string,
  was: string,
  fresh: string,
  opener?: string
): BrowserArgs {
  const at = args.tabs.findIndex((tab) => tab.id === id)
  const now = args.tabs[at]
  if (!now) return args
  if (was) return withChanged(args, { ...now, url: was })
  const gone = opener !== undefined && withoutTab(args, at)
  if (!gone) return { ...args, tabs: args.tabs.with(at, blankTab(fresh)) }
  const shows = gone.tabs.findIndex((tab) => tab.id === opener)
  return args.shown === at && shows >= 0 ? showing(gone, shows) : gone
}

/** The tabs closed lately, for Ctrl+Shift+T: the browser's, not a Pane's. */
const closed: Tab[] = []
const KEPT_CLOSED = 25

/** Keeps a closed tab to open again. */
export function keepClosed(tab: Tab): void {
  if (!tab.url) return
  closed.push(tab)
  if (closed.length > KEPT_CLOSED) closed.shift()
}

/** The tab closed last, once; none when none was. */
export function lastClosed(): Tab | undefined {
  return closed.pop()
}

/** What a tab key asks of the tabs: Chrome's, with Ctrl. */
export type TabKey =
  | "tab-new"
  | "tab-close"
  | "tab-reopen"
  | "tab-next"
  | "tab-previous"
  /** The tab at this place; Chrome's Ctrl+9 is always the last. */
  | `tab-${1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9}`

/**
 * `args` after the tab key `key`; none when it closed the last tab. A new
 * tab, or one opened again, takes the ID `id`.
 */
export function afterTabKey(
  args: BrowserArgs,
  key: TabKey,
  id: string
): BrowserArgs | null {
  switch (key) {
    case "tab-new":
      return withTab(args, blankTab(id))
    case "tab-close": {
      const gone = args.tabs[args.shown]
      if (gone) keepClosed(gone)
      return withoutTab(args, args.shown)
    }
    case "tab-reopen": {
      const back = lastClosed()
      return back ? withTab(args, { ...back, id }) : args
    }
    case "tab-next":
      return stepped(args, 1)
    case "tab-previous":
      return stepped(args, -1)
    default: {
      const place = Number(key.slice(4))
      return showing(args, place === 9 ? args.tabs.length : place - 1)
    }
  }
}

/**
 * A browser Pane's args as the window keeps them: its own, or what a
 * Banda before ADR 0132's slice 4 kept, when an Agent's tab loaded in
 * the window: a web address alone, as an Agent opened a browser, and a
 * tab that names its Project as `agents`.
 */
export type KeptArgs =
  { tabs: (Tab & { agents?: string })[]; shown: number } | { url: string }

/**
 * `kept` as the Pane's own args. What an Agent opened in the window is
 * left out: the window loads no page for an Agent now, so an address
 * alone is a browser with no tab yet, and a tab of a Project's Agents is
 * gone, the one shown with it.
 */
export function readArgs(kept: KeptArgs): BrowserArgs {
  if (!("tabs" in kept) || !Array.isArray(kept.tabs)) return NEW_BROWSER
  if (!kept.tabs.some((tab) => tab.agents)) return kept
  const tabs = kept.tabs.filter((tab) => !tab.agents)
  const before = kept.tabs.slice(0, kept.shown).filter((tab) => !tab.agents)
  return { tabs, shown: Math.min(before.length, Math.max(tabs.length - 1, 0)) }
}

/** A machine's tab to watch, last seen at `url`. */
export type Watched = { tab: number; url?: string }

/** A browser whose tabs watch the machine's tabs `watched`, and show the
 * last of them. */
export function browserWatching(watched: readonly Watched[]): BrowserArgs {
  const tabs = watched.map(({ tab, url }) => machineTab(newId(), tab, url))
  return { tabs, shown: Math.max(tabs.length - 1, 0) }
}

/** A browser that opens `url` in its one tab, `id`. */
export function browserAt(url: string, id = newId()): BrowserArgs {
  return { tabs: [{ ...blankTab(id), url }], shown: 0 }
}

/** A tab's words, of the Pane's or as its machine lists it: its page's
 * title, else its site. */
export function titleOf(tab: Pick<Tab, "title" | "url">): string {
  return tab.title || (tab.url ? siteOf(tab.url) : "New Tab")
}
