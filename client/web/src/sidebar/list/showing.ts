/** The Window asks for the list itself or a section, as the small
 * inbox asks for Working. Focus stays on the list after the request. */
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

export function useAskedTab(
  show: (tab: Tab) => void,
  list: RefObject<HTMLElement | null>,
  toOpen: () => void,
  on = true
) {
  const showing = useRef(show)
  const opening = useRef(toOpen)
  useLayoutEffect(() => {
    showing.current = show
    opening.current = toOpen
  })
  useEffect(() => {
    if (!on) return
    const take = () => {
      const tab = taken()
      if (tab === undefined) return
      if (tab !== HERE) return showing.current(tab)
      opening.current()
      list.current?.focus({ preventScroll: true })
    }
    take()
    hearing.add(take)
    return () => {
      hearing.delete(take)
    }
  }, [on, list])
}
