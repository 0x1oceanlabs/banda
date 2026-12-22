/**
 * The pages, kept in the window's layer (ADR 0013, decision 1).
 *
 * Electron destroys a `<webview>` that moves in the DOM, and a Pane is
 * drawn again whenever it moves to another column or workspace. So every
 * page lives in the window's layer, which never moves, and follows the
 * slot its Pane draws: it takes the slot's place and size, is cut to what
 * the workspace shows of it, rounds the tile's corners and darkens as the
 * tile does. It does so on the window's clock, in each tick the Tiling
 * moves in, and once after whatever else may put its slot elsewhere; at
 * rest it costs nothing (ADR 0088, decision 3). Its slot's new size comes
 * from its Tile, as the resize gate lets it through (decision 5). A page
 * whose slot is gone waits out of sight until its Pane comes back, or
 * leaves every workspace. One whose Pane goes to a window of its own goes:
 * that window has the page until the Pane is back (#4802).
 */
import type { Dialog } from "@banda/contract/browser"
import { newId, type ProjectId } from "@banda/contract"
import { followMoves } from "@banda/ui/lib/frames"
import { type Tile, tileOf } from "@banda/ui/lib/tile"
import { HELD_BY, paneLayer } from "@banda/ui/pane"
import type { ZoomStep } from "@banda/ui/lib/zoom"
import {
  type BrowserNews,
  type Driver,
  type Lend,
  PARTITION,
  type Swiped,
  type Wait,
} from "./desktop"
import { browserHost, hearNews } from "./host"
import type { Does } from "./keys"
import { type BrowserArgs, type TabKey, withTabBack } from "./tabs"

/** What the row shows of a page. */
export type PageState = {
  url: string
  title: string
  loading: boolean
  back: boolean
  forward: boolean
  /** Why it could not open; none when it did. */
  failed?: string
  /** Its renderer died: it shows nothing until it reloads. */
  crashed: boolean
  /** The site's icon, as a data URL. */
  icon?: string
  /** Banda's hands hold it for an Agent: the tab shows its mark. */
  driven: boolean
  /** The Thread that drives it with Banda's tools, by its Agent, and the
   * step it takes: the page glows, and a pill says so (ADR 0029,
   * decision 4). */
  driver: Driver | null
  /** The Threads that wait for the Person here (ADR 0029, decision 6). */
  dialog: Dialog | null
  waits: readonly Wait[]
  /** Its lend to a Thread; none while it is not lent (ADR 0083,
   * decision 4). */
  lent: Lend | null
}

/** A page not made yet. */
export const BLANK: PageState = {
  url: "",
  title: "",
  loading: false,
  back: false,
  forward: false,
  crashed: false,
  driven: false,
  driver: null,
  waits: [],
  dialog: null,
  lent: null,
}

/** The part of Electron's `<webview>` a page uses. */
type View = HTMLElement & {
  canGoBack(): boolean
  canGoForward(): boolean
  goBack(): void
  goForward(): void
  reload(): void
  reloadIgnoringCache(): void
  loadURL(url: string): Promise<void>
  getZoomLevel(): number
  getZoomFactor(): number
  setZoomLevel(level: number): void
  isDevToolsOpened(): boolean
  openDevTools(): void
  closeDevTools(): void
  getWebContentsId(): number
  downloadURL(url: string): void
}

/** Where a page shows, and whether its tile darkens it. */
type Slot = { element: HTMLElement; dimmed: boolean }

/** Where the page goes on this frame: none while it waits out of sight. */
type Place = {
  width: number
  height: number
  transform: string
  clip: string
  dim: boolean
} | null

/** Chromium's code for a load that was stopped, as by a new one. */
const ABORTED = -3

export class Page {
  private readonly box: HTMLDivElement
  private readonly view: View
  /** Darkens the page as the tile's own veil darkens the tile. */
  private readonly veil: HTMLDivElement
  /** What Banda draws over the page and not in it, as a Thread's pill:
   * the page never sees it. */
  readonly over: HTMLDivElement
  private ready = false
  /** The address it showed last; none before it showed any. */
  private shownAt = ""
  /** The address it had as it was given its last, shown or not. */
  private before = ""
  /** The tab whose page opened it, where one did. */
  opener: string | undefined
  /** Its web contents' ID, by which the desktop names it; none until it
   * attached. */
  contents: number | null = null
  /** Who waits for it to attach. */
  private attaching: ((contents: number) => void)[] = []
  private slot: Slot | null = null
  /** The Tile of its slot, while it has one: hidden, the page waits out
   * of sight and is not measured (ADR 0088, decision 4); its new size
   * moves the page before the frame shows it (decision 5). */
  private tile: Tile | null = null
  private stopWatching = () => {}
  /** What may cut the slot: its ancestors, of which those that clip as
   * the page is drawn do, and the tile's corner. The overview shows a
   * whole Strip, which clips no more, and clips its screen instead. */
  private clips: HTMLElement[] = []
  private radius = 0
  private drawn = ""
  state: PageState

  /** The ID its tab keeps it under. */
  readonly id: string

  /** It loads in the browser's profile, the Person's; the desktop
   * attaches it in no other. */
  constructor(id: string, url: string, layer: HTMLElement) {
    this.id = id
    this.state = { ...BLANK, url, loading: true }
    this.box = document.createElement("div")
    this.box.style.cssText =
      "position:absolute;top:0;left:0;background:var(--background);transform-origin:0 0"
    this.box.setAttribute(HELD_BY, id)
    this.view = document.createElement("webview") as View
    this.view.setAttribute("partition", PARTITION)
    // A page may open others; the desktop decides where (desktop/browser.ts).
    this.view.setAttribute("allowpopups", "true")
    this.view.style.cssText = "display:flex;width:100%;height:100%"
    this.view.setAttribute("src", url)
    this.veil = document.createElement("div")
    this.veil.style.cssText =
      "position:absolute;inset:0;background:black;pointer-events:none;opacity:0"
    this.over = document.createElement("div")
    this.over.style.cssText = "position:absolute;inset:0;pointer-events:none"
    this.listen()
    this.draw(null)
    this.box.append(this.view, this.over, this.veil)
    layer.append(this.box)
  }

  /** Shows the page over `element`, until `release`. */
  show(element: HTMLElement, dimmed: boolean): void {
    if (this.slot?.element !== element) {
      this.clips = ancestorsOf(element, this.box.parentElement!)
      this.radius = cornerOf(element)
      this.stopWatching()
      const tile = tileOf(element)
      this.tile = tile
      let { state, size } = tile.now()
      this.stopWatching = tile.watch((now) => {
        // Its Tile shown again, the page takes its slot's place in the next
        // tick, before the frame shows it.
        if (now.state !== state) {
          ;({ state, size } = now)
          following.again()
          return
        }
        if (now.size === size) return
        size = now.size
        // A new size: the page takes it before the frame that laid it out
        // shows, unless it waits out of sight.
        if (state !== "hidden") resized()
      })
    }
    this.slot = { element, dimmed }
    following.again()
  }

  /** The slot is gone: the page waits out of sight. */
  release(element: HTMLElement): void {
    if (this.slot?.element !== element) return
    this.slot = null
    this.stopWatching()
    this.tile = null
    following.again()
  }

  /** Its slot took another size inside its Tile, as its Pane laid its own
   * parts out again (its tabs moved, a line came or went): no Configure says
   * so, and the page takes it before the frame shows it. */
  relaid(): void {
    if (this.slot) resized()
  }

  get shown(): boolean {
    return this.slot !== null
  }

  /** Whether `node` holds the slot it shows over, as a box round it. */
  within(node: Node): boolean {
    return this.slot !== null && node.contains(this.slot.element)
  }

  focus(): void {
    this.view.focus()
  }

  /** What holds the page in the window: the browser's scope is it too,
   * as its Pane is, so a key pressed in the page runs the browser's. */
  get element(): HTMLElement {
    return this.box
  }

  /** Presses a key main took from the page, on its element (ADR 0071). */
  press(key: KeyboardEvent): void {
    this.box.dispatchEvent(key)
  }

  /** Sends a wheel event of a swipe the page had no use for on the slot
   * it lies over, in its Pane: the window's Strip hears it there, as a
   * swipe over any Pane (ADR 0025). The page says how far in its own
   * pixels, which its zoom makes larger or smaller than the window's. */
  swipe({ deltaX, deltaY }: Swiped): void {
    const zoom = this.view.getZoomFactor()
    this.slot?.element.dispatchEvent(
      new WheelEvent("wheel", {
        deltaX: deltaX * zoom,
        deltaY: deltaY * zoom,
        bubbles: true,
      })
    )
  }

  /** Goes back to the page it showed last, where a load went elsewhere,
   * as a file shown in Files does (#2763): its address, or where it
   * showed none, the one it had before (a tab restored, or one whose
   * load failed), or none. */
  stay(): string {
    const back = this.shownAt || this.before
    this.set({ url: back })
    return back
  }

  /** Whether the address it was given last, of which it shows nothing
   * yet, is `url`: a download that address started (#3366). */
  given(url: string): boolean {
    const now = this.state.url
    return now !== this.shownAt && addressKey(now) === addressKey(url)
  }

  /** Downloads `url` from the page, as a link to it would: a local file
   * the desktop refused, downloaded again within its 2 s, is saved
   * (`apps/browser/desktop/src/profile.ts`, `AGAIN_IN`). */
  download(url: string): void {
    // Attached, as a page the desktop told of is.
    try {
      this.view.downloadURL(url)
    } catch {
      // It went meanwhile.
    }
  }

  load(url: string): void {
    this.before = this.state.url
    this.set({ url, failed: undefined, crashed: false })
    void this.view.loadURL(url).catch(() => undefined)
  }

  back(): void {
    if (this.ready && this.view.canGoBack()) this.view.goBack()
  }

  forward(): void {
    if (this.ready && this.view.canGoForward()) this.view.goForward()
  }

  reload(hard = false): void {
    if (!this.ready) return
    this.set({ failed: undefined, crashed: false })
    if (hard) this.view.reloadIgnoringCache()
    else this.view.reload()
  }

  zoom(by: ZoomStep): void {
    if (!this.ready) return
    this.view.setZoomLevel(by === 0 ? 0 : this.view.getZoomLevel() + by / 2)
  }

  devtools(): void {
    if (!this.ready) return
    if (this.view.isDevToolsOpened()) this.view.closeDevTools()
    else this.view.openDevTools()
  }

  /** Calls `then` with its web contents' ID once it attached. */
  attached(then: (contents: number) => void): void {
    if (this.contents === null) this.attaching.push(then)
    else then(this.contents)
  }

  destroy(): void {
    if (this.contents !== null) byContents.delete(this.contents)
    // No Thread waits for the Person on a page that is gone.
    if (this.state.waits.length) this.waited([])
    this.stopWatching()
    this.box.remove()
  }

  /**
   * Where the slot is, cut as the workspace shows it. It only reads the
   * layout, so every page measures before any draws, and the frame lays
   * out once.
   */
  measure(): Place {
    if (this.tile?.now().state === "hidden") return null
    const slot = this.slot
    const element = slot?.element
    const width = element?.offsetWidth ?? 0
    const height = element?.offsetHeight ?? 0
    if (!slot || !element?.isConnected || !width || !height) return null
    if (this.state.crashed || this.state.failed) return null
    const rect = element.getBoundingClientRect()
    const layer = this.box.parentElement!.getBoundingClientRect()
    let { top, left, right, bottom } = rect
    for (const clip of this.clips) {
      if (!clips(clip)) continue
      const cut = clip.getBoundingClientRect()
      top = Math.max(top, cut.top)
      left = Math.max(left, cut.left)
      right = Math.min(right, cut.right)
      bottom = Math.min(bottom, cut.bottom)
    }
    if (right <= left || bottom <= top) return null
    // A slot drawn smaller than its size, as in a zoom, shows the page
    // shrunk, laid out at its own size.
    const scale = rect.width / width
    const r = this.radius
    return {
      width,
      height,
      transform: `translate(${rect.left - layer.left}px, ${rect.top - layer.top}px) scale(${scale})`,
      clip: `inset(${(top - rect.top) / scale}px ${(rect.right - right) / scale}px ${(rect.bottom - bottom) / scale}px ${(left - rect.left) / scale}px round 0 0 ${r}px ${r}px)`,
      dim: slot.dimmed,
    }
  }

  /** Writes the box's style when it changed: most frames change nothing. */
  draw(place: Place): void {
    const as = JSON.stringify(place)
    if (as === this.drawn) return
    this.drawn = as
    const style = this.box.style
    if (!place) {
      style.transform = "translate(-100000px, 0)"
      return
    }
    style.width = `${place.width}px`
    style.height = `${place.height}px`
    style.transform = place.transform
    style.clipPath = place.clip
    this.veil.style.opacity = place.dim ? "var(--tile-dim)" : "0"
  }

  /** The site's icon, which the desktop fetched. */
  iconed(icon: string): void {
    this.set({ icon })
  }

  /** An Agent drives it now, or no longer does. */
  drive(driven: boolean): void {
    this.set({ driven })
  }

  /** A Thread's Agent drives it with Banda's tools now; or none does.
   * Where its hands went is drawn as the page's zoom draws it. */
  driveBy(driver: Driver | null): void {
    const zoom = this.view.getZoomFactor()
    const at = driver?.at && { x: driver.at.x * zoom, y: driver.at.y * zoom }
    this.set({ driver: driver && { ...driver, at } })
  }

  dialogDraft: string | undefined

  draftDialog(text: string): void {
    this.dialogDraft = text
  }

  dialoged(dialog: Dialog | null): void {
    if (this.state.dialog?.id !== dialog?.id) this.dialogDraft = undefined
    this.set({ dialog })
  }

  /** Its lend now, or none. */
  lend(lent: Lend | null): void {
    this.set({ lent })
  }

  /** The Threads that wait for the Person here now. */
  waited(waits: readonly Wait[]): void {
    this.set({ waits })
    for (const watcher of waitWatchers) watcher()
  }

  private set(change: Partial<PageState>): void {
    const now = this.state
    const same = (Object.keys(change) as (keyof PageState)[]).every(
      (key) => change[key] === now[key]
    )
    if (same) return
    this.state = { ...now, ...change }
    // A page that failed or crashed shows nothing, and one loaded again shows.
    if ("crashed" in change || "failed" in change) following.again()
    changed()
  }

  /** Reads where the page can go: each read asks the desktop. */
  private moves(): Partial<PageState> {
    return this.ready
      ? { back: this.view.canGoBack(), forward: this.view.canGoForward() }
      : {}
  }

  private listen(): void {
    const view = this.view
    type Navigated = Event & { url: string; isMainFrame?: boolean }
    // Its web contents' ID, once the webview has one: at `did-attach`
    // it may not yet, as Electron says the two apart (#3725). So again at
    // `did-navigate`, before a script of the page may hold it with a
    // dialog, and at `did-stop-loading`, as a load that shows no page, of
    // a local file or a download, ends with no other.
    const attach = () => {
      if (this.contents !== null) return
      let contents: number
      try {
        contents = view.getWebContentsId()
      } catch {
        return
      }
      this.contents = contents
      byContents.set(contents, this)
      for (const then of this.attaching.splice(0)) then(contents)
      const heard = early.get(contents) ?? []
      early.delete(contents)
      heard.forEach(hear)
      changed()
    }
    view.addEventListener("did-attach", attach)
    view.addEventListener("dom-ready", () => (this.ready = true))
    view.addEventListener("did-start-loading", () =>
      this.set({ loading: true, failed: undefined })
    )
    // A load that ends says where it can go from there.
    view.addEventListener("did-stop-loading", () => {
      this.set({ loading: false, ...this.moves() })
      attach()
    })
    view.addEventListener("did-navigate", (event) => {
      this.shownAt = (event as Navigated).url
      this.set({ url: this.shownAt })
      attach()
    })
    view.addEventListener("did-navigate-in-page", (event) => {
      const { url, isMainFrame } = event as Navigated
      if (!isMainFrame) return
      this.shownAt = url
      this.set({ url, ...this.moves() })
    })
    view.addEventListener("page-title-updated", (event) =>
      this.set({ title: (event as Event & { title: string }).title })
    )
    view.addEventListener("did-fail-load", (event) => {
      const failed = event as Event & {
        errorCode: number
        errorDescription: string
        isMainFrame: boolean
        validatedURL: string
      }
      if (failed.isMainFrame && failed.errorCode !== ABORTED) {
        this.set({
          // The address asked for, which a link's is not yet here.
          url: failed.validatedURL || this.state.url,
          failed: failed.errorDescription || "It did not load.",
        })
      }
    })
    view.addEventListener("render-process-gone", () =>
      this.set({ crashed: true, loading: false })
    )
  }
}

/** The ancestors of `slot`, up to the one that holds `layer`. */
function ancestorsOf(slot: HTMLElement, layer: HTMLElement): HTMLElement[] {
  const ancestors: HTMLElement[] = []
  for (let at = slot.parentElement; at; at = at.parentElement) {
    if (at.contains(layer)) break
    ancestors.push(at)
  }
  return ancestors
}

/** Whether `element` clips what it holds, as it is drawn now. */
function clips(element: HTMLElement): boolean {
  const style = getComputedStyle(element)
  return style.overflowX !== "visible" || style.overflowY !== "visible"
}

/** The rounding of the tile's inner corner at the slot's bottom. */
function cornerOf(slot: HTMLElement): number {
  for (let at = slot.parentElement; at; at = at.parentElement) {
    const style = getComputedStyle(at)
    const radius = parseFloat(style.borderBottomLeftRadius)
    if (radius > 0) {
      return Math.max(0, radius - parseFloat(style.borderBottomWidth || "0"))
    }
  }
  return 0
}

const pages = new Map<string, Page>()

/**
 * Every page takes its slot's place: all measure, then all draw, so the
 * tick lays out once. While a box round a slot animates, it goes on in
 * the next tick.
 */
function step(): void {
  const all = [...pages.values()]
  const places = all.map((page) => page.measure())
  const going = animating()
  all.forEach((page, i) => page.draw(places[i]))
  if (going) following.again()
}

/** The pages follow their slots in every tick the window moves in, last
 * in it, after the overview has drawn the workspaces. */
const following = followMoves(step)

/** A step asked for after the slots' new sizes were heard, once: it runs
 * as the task that heard them ends, before the frame is drawn. */
let stepping = false

/** The pages take their slots' places once every Tile heard its new size,
 * so all the reads of the page come before their writes. */
function resized(): void {
  if (stepping) return
  stepping = true
  queueMicrotask(() => {
    stepping = false
    step()
  })
}

/** The window's size, heard once the first page is made. */
let sizes: ResizeObserver | undefined

/**
 * Besides the Tiling's moves and a slot's new size (`resized`), a slot
 * goes elsewhere when the window changes size, when what holds it
 * scrolls, and when a box round it animates, as the Drawer sliding in and
 * Quick Look opening do. A change of size is heard after layout and
 * before paint, so the page goes with its slot in the same frame.
 */
function watch(layer: HTMLElement): void {
  if (sizes) return
  sizes = new ResizeObserver(step)
  sizes.observe(layer)
  const around = (event: Event) => {
    const target = event.target
    if (
      target instanceof Node &&
      [...pages.values()].some((page) => page.within(target))
    )
      following.again()
  }
  const quietly = { capture: true, passive: true }
  addEventListener("scroll", around, quietly)
  addEventListener("transitionrun", around, quietly)
  addEventListener("animationstart", around, quietly)
}

/** Whether a box round a shown slot animates: then the page follows it
 * on each tick until it is done. */
function animating(): boolean {
  const all = [...pages.values()].filter((page) => page.shown)
  if (!all.length) return false
  return document.getAnimations().some((animation) => {
    const target = (animation.effect as KeyframeEffect | null)?.target
    return (
      animation.playState === "running" &&
      !!target &&
      all.some((page) => page.within(target))
    )
  })
}

/**
 * The page of `id`, made at `url` the first time, where the page of the
 * tab `opener` opened it; none outside Banda's desktop window, which
 * alone can show one.
 */
export function pageOf(id: string, url: string, opener?: string): Page | null {
  const found = pages.get(id)
  if (found) return found
  const layer = paneLayer()
  if (!layer || !("banda" in window)) return null
  watch(layer)
  const page = new Page(id, url, layer)
  page.opener = opener
  pages.set(id, page)
  changed()
  return page
}

/** `args` with the tab `id` back at what its page showed, as an address it
 * was given showed nothing in it: a file in Files (#2763) or a download
 * (#3366). */
export function tabBack(args: BrowserArgs, id: string): BrowserArgs {
  const page = pages.get(id)
  const was = page?.stay() ?? ""
  return withTabBack(args, id, was, newId(), page?.opener)
}

/** The page of `id` when it was made: a tab not shown yet has none. */
export function pageAt(id: string): Page | undefined {
  return pages.get(id)
}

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

/** `url` as Chromium asks for it, to compare: without its fragment,
 * which is never sent; as it is, where it is no address. */
function addressKey(url: string): string {
  try {
    const address = new URL(url)
    address.hash = ""
    return address.href
  } catch {
    return url
  }
}

/** The tabs a browser Pane holds now, by their pages' IDs. */
const held = new Map<string, Holder>()

/** Where a page that no browser Pane holds sends the pages it opens, by
 * its ID: an App's site, which is no tab (`SitePane`). */
const opening = new Map<string, (url: string) => void>()

/** Sends what the page of `id` opens to `open`, until what it returns is
 * called. */
export function opensTo(id: string, open: (url: string) => void): () => void {
  opening.set(id, open)
  return () => {
    if (opening.get(id) === open) opening.delete(id)
  }
}

/**
 * Keeps the pages of `ids` while a Pane holds them, shown or not, and
 * hands it what they open; returns how to let go. The window lets a
 * Pane's old args go once it drew the new ones, so the pages of tabs it
 * still holds stay.
 */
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

/** Opens a tab at `url` for an extension, where it goes; the tab's ID,
 * or none where nothing takes it. */
type Opener = (url: string) => string | undefined

/** In the browser the Person was in last, where no module starts: a
 * Pane's own window (#4889). */
const inFront: Opener = (url) => {
  const id = newId()
  const holder = frontHolder()
  holder?.open(url, { id })
  return holder && id
}

/** Where a tab an extension asks for opens: the module's start sets it,
 * as the window lets it find and open Panes. */
let opener = inFront

/** Sets where a tab an extension asks for opens; returns how to stop. */
export function openWith(open: Opener): () => void {
  opener = open
  return () => {
    if (opener === open) opener = inFront
  }
}

/** Makes the tab an extension asked for, and tells the desktop its page. */
function create(request: string, url: string): void {
  const id = opener(url)
  const page = id ? pageOf(id, url) : null
  if (!page) browserHost()?.created(request, null)
  else page.attached((contents) => browserHost()?.created(request, contents))
}

/**
 * Lets go of the page of `id` unless a Pane holds it or a slot shows it.
 * The window calls a kind's `closed` when a Pane's args change too, as a
 * tab's address does; by then the Pane holds what it still has.
 */
export function drop(id: string): void {
  const page = pages.get(id)
  if (!page || page.shown || held.has(id)) return
  page.destroy()
  pages.delete(id)
  changed()
}

const watchers = new Set<() => void>()
let version = 0

/** Calls `listener` on any change of any page; returns how to stop. */
export function watchPages(listener: () => void): () => void {
  watchers.add(listener)
  return () => watchers.delete(listener)
}

/** The Agents whose Threads drive a page now. */
export function drivers(): Set<string> {
  return new Set(
    [...pages.values()].flatMap((page) => page.state.driver?.agent ?? [])
  )
}

/** The lends of the pages, each to a Thread (ADR 0083, decision 4). */
export function lends(): Lend[] {
  return [...pages.values()].flatMap((page) => page.state.lent ?? [])
}

/** The Threads that asked the Person on a page, each with that page's
 * web contents' ID and since when. */
export function asking(): { contents: number; wait: Wait; asked: number }[] {
  return [...byContents].flatMap(([contents, page]) =>
    page.state.waits.flatMap((wait) =>
      wait.asked === undefined ? [] : [{ contents, wait, asked: wait.asked }]
    )
  )
}

/** What hears the Threads that wait on the pages change. */
const waitWatchers = new Set<() => void>()

/** Calls `listener` each time a page's waits change; returns how to stop. */
export function watchWaits(listener: () => void): () => void {
  waitWatchers.add(listener)
  return () => waitWatchers.delete(listener)
}

/** A number that changes with any page, for `useSyncExternalStore`. */
export function pagesVersion(): number {
  return version
}

function changed(): void {
  version++
  for (const watcher of watchers) watcher()
}

/** The pages by their web contents' IDs, as the desktop names them. */
const byContents = new Map<number, Page>()

// A key main took from a page is pressed on the page's element, in the
// browser's scope, so Banda's actions and the browser's hear it as their
// own; one from an extension's popup, in the window.
browserHost()?.key(({ up, page, ...pressed }) => {
  const key = new KeyboardEvent(up ? "keyup" : "keydown", {
    ...pressed,
    bubbles: true,
    cancelable: true,
  })
  const held = byContents.get(page)
  if (held) held.press(key)
  else window.dispatchEvent(key)
})

// A sideways swipe a page had no use for is the window's, as over any
// other Pane: its wheel events are sent on the page's slot.
browserHost()?.swipe(({ page, ...swiped }) =>
  byContents.get(page)?.swipe(swiped)
)

// A page's icon, the pages it opens, which its Pane makes tabs of, and
// the tabs extensions open, show and close.
hearNews((news) => {
  if (news.kind === "create") return create(news.request, news.url)
  // Any other is the window's (`host.ts`).
  if ("from" in news) hear(news)
})

type PageNews = Extract<BrowserNews, { from: number }>

/** News of a page the desktop knows before this window does: the page
 * hears it once it attached. */
const early = new Map<number, PageNews[]>()

function hear(news: PageNews): void {
  const page = byContents.get(news.from)
  if (!page) {
    early.set(news.from, [...(early.get(news.from) ?? []), news])
    return
  }
  const holder = held.get(page.id)
  if (news.kind === "dialog") page.dialoged(news.dialog)
  else if (news.kind === "icon") page.iconed(news.icon)
  else if (news.kind === "driven") page.drive(news.driven)
  else if (news.kind === "driver") page.driveBy(news.driver)
  else if (news.kind === "waits") page.waited(news.waits)
  else if (news.kind === "lent") page.lend(news.lend)
  else if (news.kind === "open") {
    const { url, background } = news
    if (holder) holder.open(url, { from: page.id, background })
    else opening.get(page.id)?.(url)
  } else if (news.kind === "downloading") {
    // The tab's own address was a download: it goes back to what it
    // showed, and keeps the address no more.
    if (page.given(news.url)) holder?.back(page.id)
  } else if (news.kind === "file") {
    // The tab's Pane shows the file its page would download, or the page
    // downloads it again, which saves it.
    if (!holder?.file(news.file, page.id)) page.download(news.url)
  } else if (news.kind === "select") holder?.show(page.id)
  else holder?.close(page.id)
}

/** What the browser's keys do to a page, of those that act on one. */
type PageDoes = Exclude<Does, "address" | TabKey>

/** What each of the browser's keys does to the page. */
export const ON_PAGE: Record<PageDoes, (page: Page) => void> = {
  reload: (page) => page.reload(),
  "reload-hard": (page) => page.reload(true),
  back: (page) => page.back(),
  forward: (page) => page.forward(),
  devtools: (page) => page.devtools(),
}
