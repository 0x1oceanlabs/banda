/**
 * `sidebar.show {tab}` (ADR 0098, decision 22): the sidebar shown on a
 * tab, with the focus in its list, as the small inbox's "7 at work ›"
 * asks for Working. The action leaves the tab here and shows the sidebar;
 * the Sidebar, as it is drawn or while it shows, takes it once, shows the
 * tab and gives its list the focus once the tab is drawn. Plain
 * `sidebar.show`, a notice's, asks no tab and takes no focus; in a narrow
 * window the list then has it all the same, in the card's place (#4823).
 * `sidebar.focus` (#4225) asks for the list as it is (`askList`): the
 * same road, with no tab to show, and the pick on the open Task's card.
 */
import { type RefObject, useEffect, useLayoutEffect, useRef } from "react"
import { type Tab, TABS } from "../model/inbox"

/** The list as it is, asked for with no tab. */
const HERE = "here"

/** The tab asked for, or the list as it is, until the Sidebar takes it. */
let asked: Tab | typeof HERE | undefined
const hearing = new Set<() => void>()

/** Whether `tab` is one of the tabs `sidebar.show` may ask for: All is
 * there only while a search runs. */
export const isTab = (tab: unknown): tab is Tab => TABS.includes(tab as Tab)

function ask(what: Tab | typeof HERE) {
  asked = what
  for (const hear of hearing) hear()
}

/** Asks the Sidebar to show `tab`, with the focus in its list. */
export const askTab = (tab: Tab) => ask(tab)

/** Asks the Sidebar to give its list the focus, on the tab in view and
 * the open Task's card. */
export const askList = () => ask(HERE)

/** The tab asked for, once: it is taken. */
function taken(): Tab | typeof HERE | undefined {
  const tab = asked
  asked = undefined
  return tab
}

/**
 * The Sidebar's half: a tab asked for as it is drawn, or later while it
 * shows, is shown by `show`, and once `tab`, the one in view, is it, the
 * list (`list`) takes the focus. The list asked for as it is takes it at
 * once, its pick put back on the open card first (`toOpen`). A list that
 * is not the sidebar's, as the small inbox's, takes none (`on`). A list
 * with no tabs (`tab` none), as one in sections, has `show` show each tab
 * asked and give the focus itself (#4252).
 */
export function useAskedTab(
  tab: Tab | undefined,
  show: (tab: Tab) => void,
  list: RefObject<HTMLElement | null>,
  toOpen: () => void,
  on = true
) {
  const showing = useRef(show)
  const opening = useRef(toOpen)
  // The tab in view, and the one whose list takes the focus once drawn.
  const shown = useRef(tab)
  const focusOn = useRef<Tab | undefined>(undefined)
  useLayoutEffect(() => {
    showing.current = show
    opening.current = toOpen
  })
  useLayoutEffect(() => {
    shown.current = tab
    // None asked (as a list with no tabs never is): the focus stays.
    if (focusOn.current === undefined || focusOn.current !== tab) return
    focusOn.current = undefined
    list.current?.focus({ preventScroll: true })
  }, [tab, list])
  useEffect(() => {
    if (!on) return
    const take = () => {
      const tab = taken()
      if (tab === undefined) return
      if (tab === HERE) {
        focusOn.current = undefined
        opening.current()
      }
      if (tab === HERE || tab === shown.current)
        return list.current?.focus({ preventScroll: true })
      // A list with no tabs, as in sections, shows each one asked itself.
      if (shown.current === undefined) return showing.current(tab)
      focusOn.current = tab
      showing.current(tab)
    }
    take()
    hearing.add(take)
    return () => {
      hearing.delete(take)
    }
  }, [on, list])
}
