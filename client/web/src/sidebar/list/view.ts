/**
 * How the Person has a sidebar list in view (the window's rule 1): one
 * store for each list, the Sidebar's and the small inbox's, which its
 * parts read by selector (`useView`) and change only by what it offers.
 * It holds the tab (ADR 0098, decision 2), each where it was scrolled to;
 * a cut list whole (`more`), until the tab changes; the groups and the
 * other machines folded; when inbox zero last told of Someday; the pick
 * in each tab (decision 13), which `usePick` moves over the list as
 * drawn; and the card whose Thread Delete asks about.
 */
import { createContext, useContext, useLayoutEffect, useState } from "react"
import { type Readable, Store, useStore } from "@banda/core/react"
import { sectionFolded, sectionKey, type Tab } from "../model/inbox"
import type { Target } from "../model/groups"
import type { Picks } from "../model/pick"
import type { Row } from "../model/rows"

/** Where this device keeps when inbox zero last told of Someday. */
const SOMEDAY = "banda.sidebar.someday"

/** When inbox zero last told of Someday on this device; none where the
 * browser keeps nothing. */
function toldSomeday(): number | undefined {
  try {
    const told = Number(localStorage.getItem(SOMEDAY))
    return told > 0 ? told : undefined
  } catch {
    return undefined
  }
}

/** This device keeps that inbox zero told of Someday at `at`. */
function tellSomeday(at: number) {
  try {
    localStorage.setItem(SOMEDAY, String(at))
  } catch {
    // A browser that keeps nothing tells of it each time; no harm.
  }
}

const scrollerOf = (list: HTMLElement | null) =>
  list?.querySelector<HTMLElement>("[data-slot=scroll-area-viewport]")

/** How the Person has a list in view. */
export type ViewState = {
  tab: Tab
  /** A cut list shown whole. */
  more: boolean
  /** The groups folded, by their keys. */
  folded: ReadonlySet<string>
  /** The other machines folded, by their names. */
  foldedHosts: ReadonlySet<string>
  /** When inbox zero last told of Someday. */
  someday: number | undefined
  /** The pick in each tab, by its key. */
  picks: Picks
  /** The card whose Thread Delete asks about: the list's own popup. */
  deleting: Row | undefined
  /** Every place stands in the one list, each a section (ADR 0188): the
   * list's own, from when it is made. */
  sections: boolean
}

const NONE: ReadonlySet<string> = new Set()

/** The attribute of a stop of the pick in the list: its key. A card has
 * `data-card` too, a Project's card among them; a group's header
 * `data-group`, its key, and `aria-expanded`; "+ N more" `data-more`. */
export const PICK = "data-pick"

/** The Archive's section's key. */
const ARCHIVE = sectionKey("archive")

/** The view a list starts with. */
const FIRST: ViewState = {
  tab: "inbox",
  more: false,
  folded: NONE,
  foldedHosts: NONE,
  someday: undefined,
  picks: {},
  deleting: undefined,
  sections: false,
}

/**
 * One list's view, kept outside React. The small inbox's (`small`, ADR
 * 0098, decision 22) is its Inbox alone: it shows no other tab, folds
 * nothing, shows no cut list whole, and tells nothing of Someday. A list
 * in `sections` (ADR 0188) has every place under one another: a tab
 * shown there is its section unfolded, and a section folds as a group
 * does.
 */
export class SidebarView implements Readable<ViewState> {
  readonly #held: Store<ViewState>
  readonly small: boolean
  // The element the list scrolls in, once drawn; where each tab was
  // left; the block a tab is shown at, until it is drawn.
  #list: HTMLElement | null = null
  readonly #scrolls = new Map<Tab, number>()
  #at: string | undefined
  // The section whose first card is picked once it is drawn.
  #first: string | undefined
  #target: Target | undefined

  constructor(small = false) {
    this.small = small
    this.#held = new Store<ViewState>({
      ...FIRST,
      sections: !small,
      someday: small ? Date.now() : toldSomeday(),
    })
  }

  readonly get = (): ViewState => this.#held.get()
  readonly subscribe = (listener: () => void) => this.#held.subscribe(listener)

  #change(change: Partial<ViewState>) {
    this.#held.set({ ...this.get(), ...change })
  }

  /** Takes the element the list scrolls in, as it is drawn; as it goes,
   * the view keeps where it was left, for the next list drawn of it. */
  readonly scrollsIn = (list: HTMLElement | null) => {
    const left = list ? null : scrollerOf(this.#list)
    if (left) this.#scrolls.set(this.get().tab, left.scrollTop)
    this.#list = list
  }

  /** As the tab in view is drawn: it comes back where it was, at once,
   * or at the block it is shown at. */
  readonly scrollBack = () => {
    const scroller = scrollerOf(this.#list)
    if (!scroller) return
    const at = this.#at
    const block = at ? scroller.querySelector(`[data-block="${at}"]`) : null
    this.#at = undefined
    scroller.scrollTop = block
      ? scroller.scrollTop +
        block.getBoundingClientRect().top -
        scroller.getBoundingClientRect().top
      : (this.#scrolls.get(this.get().tab) ?? 0)
  }

  /** A folded count, a folder's menu and the bar all take the same
   * road. Let the list draw its current order before picking the card. */
  readonly reveal = (target: Target) => {
    const folded = new Set(this.get().folded)
    if (target.group === sectionKey("arcs")) folded.add(target.group)
    else folded.delete(target.group)
    if (target.parent) folded.add(target.parent)
    this.#target = target
    this.#change({ folded })
  }

  /** As a section asked for is drawn (`show`): the block asked for comes
   * to the list's top, where the list draws it. */
  readonly scrollTo = () => {
    if (!this.get().sections) return
    const target = this.#target
    this.#target = undefined
    if (target && this.#list) {
      // The card may have left since the pointer stopped over its group.
      // Arcs are above the scroll area, in the same listbox.
      const list = this.#list.closest('[role="listbox"]') ?? this.#list
      const stops = [...list.querySelectorAll<HTMLElement>(`[${PICK}]`)]
      const at =
        stops.find((stop) => stop.getAttribute(PICK) === target.key) ??
        stops.find((stop) => stop.getAttribute("data-group") === target.group)
      if (at) {
        this.pick(this.get().tab, at.getAttribute(PICK)!)
        at.closest<HTMLElement>('[role="listbox"]')?.focus({
          preventScroll: true,
        })
        at.scrollIntoView({ block: "nearest" })
      }
      return
    }
    this.#pickFirst()
    const at = this.#at
    if (!at) return
    this.#at = undefined
    const scroller = scrollerOf(this.#list)
    const block = scroller?.querySelector(`[data-block="${at}"]`)
    if (scroller && block)
      scroller.scrollTop +=
        block.getBoundingClientRect().top - scroller.getBoundingClientRect().top
  }

  /** The first card of the section asked for (`show`'s `first`), as it
   * is drawn, or its head where it holds none drawn (#4252). */
  #pickFirst() {
    const section = this.#first
    this.#first = undefined
    const head =
      section && this.#list?.querySelector(`[data-block="${section}"]`)
    if (!head) return
    const stops = [...this.#list!.querySelectorAll(`[${PICK}]`)]
    const next = stops.slice(stops.indexOf(head) + 1)
    const end = next.findIndex((stop) =>
      stop.matches('[data-block^="section:"]')
    )
    const card = (end < 0 ? next : next.slice(0, end)).find((stop) =>
      stop.hasAttribute("data-card")
    )
    this.pick(this.get().tab, (card ?? head).getAttribute(PICK)!)
  }

  /** Reveal a section once drawn, unfolding it if needed. The Inbox
   * stays where it is. With `first`, pick the first card in the section. */
  readonly show = (next: Tab, block?: string, first = false): boolean => {
    if (this.small) return false
    const section = next === "inbox" ? "turn" : next
    const key = sectionKey(section)
    if (!this.#list?.querySelector(`[data-block="${key}"]`)) return false
    if (first) this.#first = key
    if (next !== "inbox") this.#at = block ?? key
    if (sectionFolded(section, this.get().folded)) this.toggle(key)
    else this.scrollTo()
    return true
  }

  /** Folds or unfolds the group of that key. The Archive's section,
   * shown whole, is cut again as it is folded or unfolded: it has no
   * bound. */
  readonly toggle = (key: string) => {
    if (this.small) return
    const folded = flip(this.get().folded, key)
    this.#change(key === ARCHIVE ? { folded, more: false } : { folded })
  }

  /** Shows a cut list whole, or cut again. */
  readonly toggleMore = () => {
    if (!this.small) this.#change({ more: !this.get().more })
  }

  /** Folds or unfolds another machine's part, by its name. */
  readonly foldHost = (name: string) => {
    if (!this.small)
      this.#change({ foldedHosts: flip(this.get().foldedHosts, name) })
  }

  /** Inbox zero told of Someday at `at`: this device keeps it, and this
   * window's next inbox zero this week says no more (ADR 0098, decision
   * 12). The one that told keeps its line while it shows. */
  readonly told = (at: number) => {
    if (this.small) return
    tellSomeday(at)
    this.#change({ someday: at })
  }

  /** Picks `key` in `tab`. */
  readonly pick = (tab: Tab, key: string | undefined) => {
    const { picks } = this.get()
    if (picks[tab] !== key) this.#change({ picks: { ...picks, [tab]: key } })
  }

  /** Asks whether to delete the Thread of `row`'s card; none takes the
   * question away. */
  readonly ask = (row: Row | undefined) => {
    this.#change({ deleting: row })
  }
}

/** `set` with `key` taken out, or put in where it was not. */
function flip(set: ReadonlySet<string>, key: string) {
  const next = new Set(set)
  if (!next.delete(key)) next.add(key)
  return next
}

/** The view of the list a part is drawn in; none outside one. */
export const ViewContext = createContext<SidebarView | undefined>(undefined)

/** The view outside any list: the first, which nothing changes. */
const STILL: Readable<ViewState> = {
  get: () => FIRST,
  subscribe: () => () => {},
}

/** `select` of the view of the list a part is drawn in, drawn again only
 * as that changes. A `select` made once spares React a read. */
export function useView<S>(select: (view: ViewState) => S): S {
  return useStore(useContext(ViewContext) ?? STILL, select)
}

/** Whether the list has every place in it, each a section. */
export const inSections = (view: ViewState) => view.sections

/** The tab in view. */
export const tabInView = (view: ViewState) => view.tab

/** The key picked in the tab in view. */
export const pickedOf = (view: ViewState) => view.picks[view.tab]

const whole = (view: ViewState) => view

/** A view of the list in sections, for its place to keep while the list
 * comes and goes. */
export const sectionsView = () => new SidebarView()

/**
 * A list's view, made as the list is first drawn (`small` for the small
 * inbox's), or the one its place keeps (`kept`), and how it stands now.
 * The list scrolls in the element `scrollsIn` takes, which keeps each tab
 * where it was left: apart from the view, else React's compiler reads the
 * whole view as a ref.
 */
export function useSidebarView(small = false, kept?: SidebarView) {
  const [own] = useState(() => kept ?? new SidebarView(small))
  const view = kept ?? own
  const state = useStore(view, whole)
  useLayoutEffect(() => view.scrollBack(), [view, state.tab])
  useLayoutEffect(() => view.scrollTo(), [view, state.folded])
  return { view, state, scrollsIn: view.scrollsIn }
}
