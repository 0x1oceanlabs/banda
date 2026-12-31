/**
 * The Top layer's one stack (ADR 0110, step 3): what shows over the
 * Panes, which of it is on top, what Esc takes away, and where the keys
 * go back as a part of it goes. Each part says its layer and how it
 * closes; nothing but the stack works out who is over whom.
 *
 * Esc. The stack normally hears Esc last, at the window, so whoever keeps one
 * for itself stops it and the stack never hears it: a field, as a find
 * bar; a Pane's own key, which the keys' router stops; a terminal's
 * program; a menu, a select or a dialog of Banda UI, which closes itself
 * and stops the Esc it took. All of Banda UI's are on the layer `top`,
 * over every part the stack closes, so they go first. An Esc an input
 * method composes with is the field's. The rest takes away the part on
 * top, one for each Esc. A whole-window Quick Look leaves focus in the
 * Pane it covers. It takes Esc there before the Pane can act on it.
 *
 * The keys. The stack remembers where they last were on each level: in
 * each part that takes them, and under them all, in a Pane's tile or a
 * field of the Sidebar. As a part goes while it has the focus, or left it
 * nowhere, they go back to the level now on top, at that place, with the
 * caret where it was: a field in the Sheet under a menu, the message of
 * the Thread in front. With the place gone, they go to the part's root,
 * or to the Pane in front. What took the focus meanwhile, as a Pane a
 * menu's row opened, keeps it.
 */
import { keyTarget } from "@banda/ui/hooks/use-key-return"
import { cancelFrame, onDraw } from "@banda/ui/lib/frames"
import { FIELDS } from "@banda/ui/lib/keys"
import { holderOf, IN_PROGRAM, tileInFront } from "@banda/ui/pane"
import { heightOf, type Layer } from "./layers"

/** What a part of the Top layer says of itself while it shows. */
export type Shown = {
  /** Its name, which its root on the page says too, as `data-top`. */
  part: string
  /** The layer it lies on. */
  layer: Layer
  /** Whether it takes the keys while it shows. Quick Look does not: the
   * Pane it was opened from keeps them. */
  keys: boolean
  /** Takes it away, as Esc does. A part that closes on its own Esc and
   * stops it, as a dialog of Banda UI, gives none. */
  close?: () => void
}

/** The layers of what the Person opens over the Panes (`held`). */
const OVER: ReadonlySet<Layer> = new Set<Layer>(["sheet", "top"])

/** A part's root says its name. */
const PART = "[data-top]"

/** A menu or a dialog of Banda UI while it is open, not as it fades. */
export const POPUP =
  "[data-open]:is([role=menu], [role=dialog], [role=alertdialog])"

/** Under the Top layer the keys stay in a Pane's tile, or in a field of
 * the Sidebar; a button pressed on the way, as its gear, is not a place
 * they stay. */
function staysAt(element: HTMLElement): boolean {
  return (
    element.closest("[data-tile]") !== null ||
    (element.matches(FIELDS) && inSidebar(element))
  )
}

function inSidebar(element: HTMLElement): boolean {
  return element.closest("[data-sidebar]") !== null
}

/** The overview while it is open: under it the tiles take no keys. */
const OPEN_OVERVIEW = '[data-overview-state="open"]'

/** The Sheet closes if the keys go to a Pane, a page it holds, the
 * Drawer or the Overview. The wide sidebar and Bar stay in use. */
export function awayTo(element: Element | null): boolean {
  return (
    element?.closest(
      "[data-drawer], [data-overview-state], [data-next-card]"
    ) != null || holderOf(element) !== null
  )
}

function rootOf(part: string): HTMLElement | null {
  return document.querySelector<HTMLElement>(`[data-top="${CSS.escape(part)}"]`)
}

/** The list of Tasks where it stands in the card's place, in a narrow
 * window: the tiles under it take no keys (`next/Side.tsx`). */
const LIST_ACROSS = "[data-across] [role=listbox]"

/** The Pane in front in the card while that list covers it, which has no
 * focus to say so. */
const COVERED = '[data-next-card] [data-tile][data-selected="true"]'

/** Who has the keys under the Top layer: the open overview, else the list
 * across the card, else the tile of the Pane in front. The lifted
 * Drawer's own is inert. */
function under(): HTMLElement | null {
  return (
    document.querySelector<HTMLElement>(OPEN_OVERVIEW) ??
    document.querySelector<HTMLElement>(LIST_ACROSS) ??
    tileInFront()
  )
}

/** What has the focus; none while it is nowhere. */
function focusNow(): Element | null {
  const at = document.activeElement
  return at && at !== document.body ? at : null
}

/** A place the keys were: the element as the page has it, the one in it
 * that had the focus, where it draws in a tree of its own, as the file
 * tree does, and the caret as it was when the focus left a text edited
 * in place, as a message: a field that takes the focus takes the page's
 * selection too. */
type Place = { at: HTMLElement; inner: HTMLElement; caret?: Range }

/** Puts the caret back where it was, if that text is still there. */
function putCaret(caret: Range | undefined) {
  if (!caret?.startContainer.isConnected) return
  const selection = document.getSelection()
  selection?.removeAllRanges()
  selection?.addRange(caret)
}

export class Stack {
  /** What shows, in the order it came. */
  #shown: Shown[] = []
  /** Where the keys last were in each part. */
  #places = new Map<string, Place>()
  /** Where they last were under them all (`staysAt`). */
  #home: Place | undefined
  /** Whether a Pane's tile has had the keys since the Window started. */
  #paneHad = false
  /** How many popups of Banda UI are open (`popup`). */
  #popups = 0
  /** Whether a part over the Panes took the keys before any Pane had them,
   * until one has. */
  #over = false
  /** The Pane that is only seen again (`seeAgain`), until a Pane has the
   * keys or the list comes back over it. */
  #seenAgain: string | undefined
  /** The Pane that a part over the Panes, which held it, has just given the
   * keys as it went. One that comes in its place in the same turn, as
   * Settings chosen in the Banda menu, holds it on (#4575). */
  #freed: string | undefined
  /** The first Pane in front under a popup, until a Pane has the keys. */
  #under: string | undefined
  /** Who hears `held` change. */
  #told = new Set<() => void>()

  /** Follows the page for as long as the Window lives: where the keys
   * go, and Esc. Gives what stops it. */
  follow(): () => void {
    this.#heard(document.activeElement, document.activeElement)
    const onFocus = (event: FocusEvent) =>
      this.#heard(event.target, event.composedPath()[0] ?? null)
    const onBlur = (event: FocusEvent) => this.#left(event.target)
    const beforePane = (event: KeyboardEvent) => this.esc(event, true)
    const onKey = (event: KeyboardEvent) => this.esc(event)
    document.addEventListener("focusin", onFocus, true)
    document.addEventListener("focusout", onBlur, true)
    window.addEventListener("keydown", beforePane, true)
    window.addEventListener("keydown", onKey)
    return () => {
      document.removeEventListener("focusin", onFocus, true)
      document.removeEventListener("focusout", onBlur, true)
      window.removeEventListener("keydown", beforePane, true)
      window.removeEventListener("keydown", onKey)
    }
  }

  /** A part shows. Gives what it calls as it goes, which gives the keys
   * back where they were. */
  show(shown: Shown): () => void {
    this.#shown.push(shown)
    const over = shown.keys && OVER.has(shown.layer)
    this.#over ||= over && !this.#paneHad
    if (over) this.#seenAgain ??= this.#freed
    this.#tell()
    return () => {
      this.#shown = this.#shown.filter((one) => one !== shown)
      const over = this.#over
      this.#back(rootOf(shown.part))
      if (over && !this.#over) {
        this.#freed = tileInFront()?.dataset.tile
        queueMicrotask(() => (this.#freed = undefined))
      }
      this.#places.delete(shown.part)
      this.#tell()
    }
  }

  /** A popover or a menu of Banda UI opens, which closes itself and gives
   * the keys back itself: the stack only leaves it them (`held`). Gives
   * what it calls as it closes: the focus may be nowhere then, as after a
   * pick in the small Inbox, and no focus event says so (#5228). */
  readonly popup = (): (() => void) => {
    this.#popups++
    this.#tell()
    return () => {
      this.#popups--
      // Once it is off the page, if it goes while open.
      queueMicrotask(() => this.#tell())
    }
  }

  /** Whether the Panes leave the keys alone (#4563): a part the Person
   * opens over them, as Settings, or a popup came with the keys before any
   * Pane had them since the Window started, and it shows still, or the
   * keys went from it to a field elsewhere than in a Pane, as the
   * Sidebar's search. The Pane in front, drawn after it, as a Task of
   * another machine is, takes them once they come back to it.
   *
   * So does the Pane `entry` that is only seen again (`seeAgain`), and the
   * first Pane in front under a popup: once that closes, it takes the keys
   * if they are nowhere, and leaves them where the popup led, as the small
   * Inbox to the Sidebar's list. Another, which the Person asks for, as a
   * new Task, takes them. */
  held(entry: string): boolean {
    const popup = !this.#paneHad && this.#popups > 0
    // Each Pane asks again once it is drawn, the first one in front too.
    if (popup) this.#under ??= tileInFront()?.dataset.tile
    const first = entry === this.#under || (popup && this.#under === undefined)
    if (entry !== this.#seenAgain && !this.#over && !first) return false
    const at = focusNow()
    return (
      (first && (popup || at?.closest("[data-closed]") === null)) ||
      this.#covers() ||
      (at !== null && at.matches(FIELDS) && at.closest(PART) === null)
    )
  }

  /** Whether a part that takes the keys lies over the Panes. */
  #covers(): boolean {
    return this.#shown.some((one) => one.keys && OVER.has(one.layer))
  }

  /** The Person is about to take the list across the card away, and asks
   * for no Pane by it: under such a part, as Settings, the one in front in
   * the card leaves it the keys (#4838). */
  seeAgain(): void {
    if (this.#covers() && document.querySelector(LIST_ACROSS))
      this.#seenAgain =
        document.querySelector<HTMLElement>(COVERED)?.dataset.tile
  }

  /** A field or popup gives the keys back where they were. A Sheet or
   * menu opened over that place keeps them. With the place gone they
   * fall to the level now on top, as when a part closes (`#back`). */
  returnTo(before: HTMLElement | null): HTMLElement | null {
    const { layer, place, root } = this.#level()
    if (!layer || !OVER.has(layer)) return before ?? root
    if (
      before &&
      (root?.contains(before) ||
        (layer === "sheet" &&
          !awayTo(before) &&
          !before.closest("[data-across]")))
    )
      return before
    return keyTarget(place?.inner ?? null) ?? root
  }

  /** Another took the place under the Top layer, as the list across the
   * card (#4823): the keys go there, unless a part lies over it, as Quick
   * Look, whose Esc the list would take, or a popup that gives them back
   * itself; as that part goes, they do. */
  settle(): void {
    const at = document.activeElement
    if (this.#shown.length > 0 || at?.closest(POPUP)) return
    const to = under()
    if (!to?.contains(at)) to?.focus({ preventScroll: true })
  }

  /** Settles, and for as long as that one stands there, keys that fall
   * to nothing go to it (#4838): what is no part of the stack, as the
   * overview, the question before a Pane closes or a menu of the card,
   * gives them back to a tile, which takes none under it. A popup open
   * still has them first, as a dialog whose button rests while it works.
   * Gives what stops it. */
  stand(): () => void {
    this.#seenAgain = undefined
    this.settle()
    let asked: number | undefined
    // On the next draw: what goes may give them to another place yet.
    const onFall = (event: FocusEvent) => {
      if (event.relatedTarget !== null || asked !== undefined) return
      asked = onDraw(() => {
        asked = undefined
        if (focusNow()) return
        const popup = [...document.querySelectorAll<HTMLElement>(POPUP)].at(-1)
        if (popup) popup.focus({ preventScroll: true })
        else this.settle()
      })
    }
    document.addEventListener("focusout", onFall, true)
    return () => {
      document.removeEventListener("focusout", onFall, true)
      if (asked !== undefined) cancelFrame(asked)
    }
  }

  /** Hears `held` change; gives what stops it. */
  readonly subscribe = (listener: () => void): (() => void) => {
    this.#told.add(listener)
    return () => this.#told.delete(listener)
  }

  #tell() {
    for (const listener of this.#told) listener()
  }

  /** The part on top: on the highest layer, the last that came there. */
  onTop(): Shown | undefined {
    return this.#highest(this.#shown)
  }

  /** Take a covered Pane's Esc before its actions, any other Esc after
   * whatever keeps it has had a chance to stop it. */
  esc(event: KeyboardEvent, beforePane = false): void {
    if (event.key !== "Escape" || event.isComposing) return
    const part = this.onTop()
    if (!part?.close) return
    if (beforePane) {
      // Only a plain Esc in a Pane behind a whole-window Quick Look
      // (#4893). A popup or the field's own suggestions still go first.
      const at = event.target
      if (
        part.layer !== "peek" ||
        event.altKey ||
        event.ctrlKey ||
        event.metaKey ||
        event.shiftKey ||
        !(at instanceof Element) ||
        !at.closest("[data-tile]") ||
        at.closest(
          `${PART}, ${IN_PROGRAM}, [data-takes-keys], [aria-autocomplete=list]`
        ) ||
        !rootOf(part.part)?.hasAttribute("data-whole") ||
        document.querySelector(POPUP)
      )
        return
      // The Window's key router listens on this same target.
      event.stopImmediatePropagation()
    }
    event.preventDefault()
    part.close()
  }

  /** Takes away the part on `layer`, wherever the focus is and whatever
   * lies over it, as `pane.close` takes the Sheet (ADR 0102, decision 5);
   * false when none shows there, or the one there closes only by itself. */
  close(layer: Layer): boolean {
    const close = this.#shown.findLast((one) => one.layer === layer)?.close
    close?.()
    return close !== undefined
  }

  /** Where the keys are, by the stack: the place they last were in the
   * highest part that takes them, else under them all, if it is still
   * there; and what they fall to with that place gone: the part's root,
   * or the tile of the Pane in front, none with no Pane. */
  #level(): { layer?: Layer; place?: Place; root: HTMLElement | null } {
    const holder = this.#highest(this.#shown.filter((one) => one.keys))
    const panel = holder ? rootOf(holder.part) : under()
    // The Drawer takes the keys on its tile. Its root cannot take them.
    const root =
      holder?.layer === "drawer" && panel ? tileInFront(panel) : panel
    const place = holder ? this.#places.get(holder.part) : this.#home
    const there =
      place?.at.isConnected &&
      (root?.contains(place.at) || (!holder && inSidebar(place.at)))
    return { layer: holder?.layer, place: there ? place : undefined, root }
  }

  #highest(parts: readonly Shown[]): Shown | undefined {
    return parts.reduce<Shown | undefined>(
      (top, one) =>
        top && heightOf(top.layer) > heightOf(one.layer) ? top : one,
      undefined
    )
  }

  #heard(target: EventTarget | null, inner: EventTarget | null) {
    if (!(target instanceof HTMLElement)) return
    const place = {
      at: target,
      inner: inner instanceof HTMLElement ? inner : target,
    }
    const part = target.closest(PART)?.getAttribute("data-top")
    if (part) this.#places.set(part, place)
    else if (staysAt(target)) this.#home = place
    // While a Pane leaves them alone, where they go may hold or free it.
    const holds = this.#seenAgain !== undefined || !this.#paneHad
    if (target.closest("[data-tile]")) {
      this.#paneHad = true
      this.#over = false
      this.#seenAgain = undefined
      this.#under = undefined
    }
    if (holds) this.#tell()
  }

  /** The focus leaves `target`: the place there keeps its caret. */
  #left(target: EventTarget | null) {
    const place = [this.#home, ...this.#places.values()].find(
      (one) => one?.at === target
    )
    const selection = document.getSelection()
    if (!place || !selection || selection.rangeCount === 0) return
    const caret = selection.getRangeAt(0)
    if (place.inner.contains(caret.startContainer))
      place.caret = caret.cloneRange()
  }

  /** As the part at `root` goes, the keys go back, unless something
   * outside it has them. With nowhere to go, they stay in it while it
   * fades, so the window's keys work meanwhile (#1065). */
  #back(root: HTMLElement | null) {
    const lost = () => {
      const at = focusNow()
      return !at || root?.contains(at) === true
    }
    if (!lost()) return
    const { place, root: level } = this.#level()
    for (const to of [place?.inner, place?.at, level, root]) {
      to?.focus({ preventScroll: true })
      if (lost()) continue
      if (to === place?.inner) putCaret(place?.caret)
      return
    }
  }
}

/** The Window's stack: one Window is one page. */
export const top = new Stack()
