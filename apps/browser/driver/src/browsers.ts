/**
 * The Chromiums the driver runs and their tabs (ADR 0132, decisions 3
 * and 4): one headless shell per profile folder, a Project's, started by
 * Playwright over a pipe on the first tab opened in it, and closed a
 * while after its last tab closed. A tab's id counts up across them all.
 * The sandbox is on: only a test on a system that refuses it turns it
 * off, through `sandbox`, which the program never sets (main.ts).
 */
import { mkdirSync, openSync, closeSync, rmSync } from "node:fs"
import { basename, extname, join, resolve } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import type {
  Act,
  Driving,
  Input,
  ReadTab,
  Screenshot,
  SeenTab,
  Shown,
} from "@banda/contract/browser"
import {
  type Browser,
  type BrowserContext,
  type CDPSession,
  chromium,
  type Download,
  type Frame,
  type Page,
} from "playwright-core"
import { blocking, lists } from "./blocker"
import { capture, captured } from "./capture"
import {
  actOf,
  addressOf,
  checkedOf,
  countOf,
  type Fields,
  invalid,
  tabOf,
  text,
  viewerOf,
  waitOf,
} from "./decode"
import { held, unlessDialog, waitsFor } from "./dialogs"
import { iconAt } from "./icons"
import { act, type Pointing, raced, timedOut, waitFor } from "./hands"
import {
  activates,
  ANSWERED,
  type Answer,
  answers,
  COPIED,
  copies,
  COPIES,
  COPYING,
  dispatch,
  inputsOf,
  pointsAt,
  refocuses,
  SELECTED,
  shapeAt,
  shapeOf,
  TYPING,
} from "./input"
import { keyboard } from "./keys"
import { checkVisual, measureVisual } from "./laying"
import { ERROR_PAGE, loads, type Why } from "./loads"
import {
  ANSWERING,
  during,
  go,
  goesFrom,
  HISTORY,
  hostAt,
  read,
  SETTLING,
  shown,
  titled,
  Unopened,
  webHost,
} from "./page"
import { messageOf, noTab, Refusal, wentElsewhere } from "./refusal"
import { goingTo, opening, POINTING, READING, stepOf } from "./steps"
import {
  layoutFor,
  layOut,
  type Viewer,
  type Watched,
  watched,
  type Watching,
} from "./watch"

/** How long a profile's Chromium runs on once its last tab closed. */
const IDLE = 60_000
/** How long after the browser had no page to ask a tab's history of it is
 * asked again. */
const RESETTING = 100
/** What a tab's session answers `ask`: it is with no page for a moment as
 * the browser changes its process, and is asked once more then. */
const twice = <T>(ask: () => Promise<T>) =>
  ask().catch(() => sleep(RESETTING).then(ask))

/** How long a page whose load failed has to show so, once Playwright said
 * it: a few frames, and more on a machine at work. */
const LANDING = 3_000

/** The least time between two times the driver says its tabs changed:
 * what changes sooner is said with the next. */
const CHANGING = 100

/** What a page tells the driver its title changed by, as the driver binds
 * it in each. */
const TITLED = "bandaTitled"

/** The script before each page's own: a title its top frame sets once
 * its document is read, as a single-page app does, goes to the driver
 * (#4238). The one it was read with, `load` says. */
const TITLES = `(() => {
  if (window !== window.top) return
  let told
  const check = () => {
    if (document.title === told) return
    told = document.title
    const to = globalThis.${TITLED}
    if (typeof to === "function") void to()
  }
  // The title's own text, and the head's children for a title added or
  // put in its place: not each script or style the page adds.
  const titles = new MutationObserver(check)
  const watch = () => {
    titles.disconnect()
    const title = document.head.querySelector("title")
    if (title)
      titles.observe(title, { subtree: true, childList: true, characterData: true })
  }
  const read = () => {
    told = document.title
    if (!document.head) return
    new MutationObserver(() => (watch(), check())).observe(document.head, { childList: true })
    watch()
  }
  document.addEventListener("DOMContentLoaded", read, { once: true })
})()`

/** How long after a page set its title the driver says its tabs changed,
 * and again where it set another meanwhile: the browser has the title by
 * then, where the list reads it, and a title that changes all the time
 * is said once a second. */
const RETITLING = 1_000

/** How many of the icons a page names the driver tries, `/favicon.ico`
 * last (#4343). */
const ICONS_TRIED = 4

/** The size a page is laid out for and pictured at, until a watcher's
 * Pane sets its own (watch.ts). */
const VIEWPORT = { width: 1280, height: 800 }

export type Options = {
  /** The headless shell's program. */
  chromium: string
  /** The id of the first tab opened; 1 when left out. */
  firstTab?: number
  /** How long a profile's Chromium runs on once its last tab closed, in
   * milliseconds: a minute, unless a test says. */
  idle?: number
  /** How long after an act in a page it may open a file chooser, in
   * milliseconds: as Chromium lets it, unless a test says. */
  opens?: number
  /** The file the blocker's lists are kept in, a day: none keeps them
   * only while the driver runs. */
  lists?: string
  /** For tests alone, on a system that refuses Chromium's sandbox to the
   * program they run: false starts it without. Banda never does (ADR
   * 0132, decision 2). */
  sandbox?: boolean
}

/** How long a page has to say what is read from it for the Person: one
 * that is busy holds up none of their acts. */
const SAYING = 1_000

/** How often the pointer's shape is read again while the Person's
 * pointer moves over a page: it follows it, and asks the page little. */
const SHAPING = 100
/** How long after a wheel it is read again: as long as Chromium scrolls
 * smoothly. */
const SCROLLING = 300

/** How long after a Person's act in a page what it copies is theirs:
 * shorter than Chromium's user activation, so a copy that comes late is
 * no one's (#3544). */
const ACTIVE = 1_000
/** How long after an act in a page it may open a file chooser: Chromium's
 * user activation, without which it opens none. */
const OPENS = 5_000
/** How long an Agent's upload waits for a Person to stop acting in the
 * page. */
const RESTING = 5_000

/** Whether `a` and `b` are of one origin, and not an opaque one. */
const sameOrigin = (a: string, b: string) => {
  const origin = URL.parse(a)?.origin
  return !!origin && origin !== "null" && URL.parse(b)?.origin === origin
}

/** What answers the driver's requests. */
export type Calls = {
  /** Does `method` with `params`, and answers what it gives: refused
   * with a `Refusal`. Calls on one tab run one after another, in the
   * order they came; the Person's acts there in an order of their own,
   * which waits for none of those. One in a tab's turn ends as `cut`
   * aborts, as the engine cancels it: what it began stops where it can. */
  call(method: string, params: Fields, cut?: AbortSignal): Promise<unknown>
  /** Closes every Chromium it started. */
  close(): Promise<void>
  /** Who hears what the watchers of its tabs are told, each by its
   * watch's id. */
  hears(say: Said): void
  /** Who hears that something of its tabs changed, for one who lists
   * them again: a tab opened or closed, an Agent took one or its step
   * changed, a page went to another address or loaded. Said once in
   * `CHANGING` at most, and what changed is not said. */
  follows(changed: () => void): void
  /** Who keeps which tabs there are: each is told as it opens, with the
   * Project its profile's `open` named, and as it closes, at once and
   * before any answer that names it (#2023). */
  keeps(heard: (line: Kept) => void): void
}

/** A tab that opened in a Project's profile, or closed: `opener`, the tab
 * whose page opened it, where its own page closed it. */
export type Kept =
  { opened: number; project: string } | { closed: number; opener?: number }

/** What a watch is told, as it happens. */
export type Said = (watch: number, event: Watching) => void

type Profile = {
  readonly folder: string
  /** The Project whose profile it is, as the `open` that started it said. */
  readonly project: string
  readonly context: BrowserContext
  readonly tabs: Map<number, Tab>
  /** Why one of its pages did not open. */
  readonly why: Why
  /** Where its pages' downloads go, as the last `open` said. */
  downloads: string
  /** The tabs being opened in it now: it does not quit under them. */
  opening: number
  /** Turns its tabs' blocker on or off, as each `open` says (blocker.ts). */
  block: (on: boolean) => Promise<void>
  quitting: NodeJS.Timeout | undefined
}

type Tab = {
  readonly id: number
  readonly page: Page
  readonly profile: Profile
  readonly dialogs: ReturnType<typeof held>
  /** Its own CDP session, for what the browser knows of it. */
  readonly session: () => Promise<CDPSession>
  /** Hears of each file it begins to download, by the path it is saved
   * at. */
  readonly downloading: Set<(path: string) => void>
  /** Its last call, which the next one waits for. */
  last: Promise<unknown>
  /** The tree of its last snapshot, which names a step's elements. */
  tree: string
  /** The Agent whose calls came to it last, and the step it took. */
  driver: Driving | null
  /** The tab whose page opened it. */
  opener: number | undefined
  /** Its watchers, while it has any, each one's viewer in the order
   * they came (`viewers`), and what it is laid out for: the last of
   * them to come that still watches. Each coming and going waits for
   * the one before it, `viewed`. */
  watch: Watched | undefined
  readonly viewers: Map<number, Viewer>
  layout: Viewer | undefined
  viewed: Promise<unknown>
  /** The Person's last acts in it, which their next wait for. */
  acting: Promise<unknown>
  /** Whether its page's focus is where one types, as its watchers were
   * told last. */
  typing: boolean
  /** The wait to say a title its page set, and whether it set another
   * meanwhile (#4238). */
  retitling: { again: boolean } | undefined
  /** Its page's icon, as a `data:` address, and the reads of it begun,
   * the last of which says it (#4343). */
  icon: string | undefined
  iconing: number
  /** Where the Person's pointer is in its page, and the reading of the
   * pointer's shape there under way, which reads again once it is done
   * when the pointer went on meanwhile (`again`). */
  pointer: { x: number; y: number } | undefined
  shaping: { again: boolean } | undefined
  /** Whose act in the page came last, a watch's or an Agent's (`null`),
   * until when what the page copies is theirs, and whether it copied
   * (#3544). */
  actor: { watch: number | null; until: number; copied: boolean } | undefined
  /** When something was last done in its page, by whomever, and when
   * what a Person's act began last went on: a file chooser may open for
   * `opens` after (#4998). */
  done: number
  pressed: number
}

/** A name in `folder` no file has, as `name` or with a number after it,
 * taken at once with an empty file: no download writes over another. */
function free(folder: string, name: string): string {
  mkdirSync(folder, { recursive: true })
  // Only the file's own name, whatever the site suggested.
  const plain = basename(name).replace(/^\.+$/, "") || "download"
  const end = extname(plain)
  const stem = plain.slice(0, plain.length - end.length)
  for (let n = 0; ; n++) {
    const path = join(folder, n ? `${stem} (${n})${end}` : plain)
    try {
      closeSync(openSync(path, "wx"))
      return path
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "EEXIST") throw error
    }
  }
}

/** What Playwright threw, as the Agent hears it. */
const refusal = (error: unknown) =>
  error instanceof Refusal ? error : new Refusal({ message: messageOf(error) })

export function browsers(options: Options, log = console.error): Calls {
  const idle = options.idle ?? IDLE
  const opens = options.opens ?? OPENS
  const blocker = lists(options.lists, log)
  let next = options.firstTab ?? 1
  /** Each profile's Chromium, by its folder, from when it starts. */
  const profiles = new Map<string, Promise<Profile>>()
  /** Each Chromium that quits now: its profile is not started again
   * until it has, as one folder is one Chromium's. */
  const quits = new Map<string, Promise<void>>()
  const tabs = new Map<number, Tab>()
  const pages = new WeakMap<Page, Tab>()
  /** The tab each watch that is open watches, by the watch's id. */
  const watching = new Map<number, Tab>()
  /** The tab each Agent's own call came to last, by the Agent: the one
   * it is in now (#4257). */
  const here = new Map<string, Tab>()
  let say: Said = () => {}
  let follower = () => {}
  let keeper: (line: Kept) => void = () => {}
  /** When it last said its tabs changed, and what says so once more
   * when they changed again too soon after. */
  let changedAt = 0
  let changing: NodeJS.Timeout | undefined

  /** Something of the tabs changed. */
  const changed = () => {
    if (changing) return
    const tell = () => {
      changing = undefined
      changedAt = Date.now()
      follower()
    }
    const wait = changedAt + CHANGING - Date.now()
    if (wait <= 0) tell()
    else changing = setTimeout(tell, wait)
  }

  const quit = (profile: Profile) => {
    clearTimeout(profile.quitting)
    profiles.delete(profile.folder)
    const gone = profile.context
      .close()
      .catch((error: unknown) => log(`browser-driver: ${messageOf(error)}`))
      .finally(() => {
        if (quits.get(profile.folder) === gone) quits.delete(profile.folder)
      })
    quits.set(profile.folder, gone)
    return gone
  }

  /** Lets `profile`'s Chromium quit once it had no tab for `idle`. */
  const rest = (profile: Profile) => {
    clearTimeout(profile.quitting)
    if (profile.tabs.size || profile.opening) return
    profile.quitting = setTimeout(() => void quit(profile), idle)
  }

  /** Saves `download` in the profile's folder for them, under a name no
   * file there has, and tells its tab where. */
  const save = (tab: Tab, download: Download) => {
    let path: string
    try {
      path = free(tab.profile.downloads, download.suggestedFilename())
    } catch (error) {
      log(`browser-driver: a download was not saved: ${messageOf(error)}`)
      return void download.cancel().catch(() => {})
    }
    for (const heard of tab.downloading) heard(path)
    download.saveAs(path).catch((error: unknown) => {
      rmSync(path, { force: true })
      log(`browser-driver: ${path} was not saved: ${messageOf(error)}`)
    })
  }

  /** `page` of `profile` as a tab: with the next id, when it is none
   * yet. */
  const keep = (profile: Profile, page: Page): Tab => {
    const kept = pages.get(page)
    if (kept) return kept
    let opened: Promise<CDPSession> | undefined
    const session = () =>
      (opened ??= profile.context.newCDPSession(page).catch((error) => {
        // One that did not open is asked for again.
        opened = undefined
        throw error
      }))
    const tab: Tab = {
      id: next++,
      page,
      profile,
      dialogs: held(page, session, () => byPerson(tab)),
      session,
      downloading: new Set(),
      last: Promise.resolve(),
      tree: "",
      driver: null,
      opener: undefined,
      watch: undefined,
      viewers: new Map(),
      layout: undefined,
      viewed: Promise.resolve(),
      acting: Promise.resolve(),
      typing: false,
      retitling: undefined,
      icon: undefined,
      iconing: 0,
      pointer: undefined,
      shaping: undefined,
      actor: undefined,
      done: 0,
      pressed: 0,
    }
    pages.set(page, tab)
    tabs.set(tab.id, tab)
    profile.tabs.set(tab.id, tab)
    keeper({ opened: tab.id, project: profile.project })
    void page.opener().then(
      (by) => (tab.opener = by ? pages.get(by)?.id : undefined),
      () => {}
    )
    clearTimeout(profile.quitting)
    changed()
    // Where its page is, and its title, which the list reads.
    page.on("framenavigated", (frame) => {
      if (frame !== page.mainFrame()) return
      changed()
      tab.watch?.landed()
    })
    page.on("load", () => {
      changed()
      void iconed(tab)
    })
    page.on("download", (download) => save(tab, download))
    // A new page has its focus elsewhere.
    page.on("domcontentloaded", () => {
      void typed(tab)
      // A new page comes under a pointer that stays.
      shaped(tab)
    })
    page.on("close", () => {
      gone(tab)
      rest(profile)
    })
    return tab
  }

  /** `tab` closed: it is no tab, and its watchers hear so. */
  const gone = (tab: Tab) => {
    if (tabs.delete(tab.id)) {
      keeper({ closed: tab.id, opener: tab.opener })
      changed()
    }
    tab.profile.tabs.delete(tab.id)
    for (const [watch, of] of watching) if (of === tab) watching.delete(watch)
    for (const [agent, of] of here) if (of === tab) here.delete(agent)
    tab.watch?.end()
    tab.watch = undefined
  }

  /** Tells `tab`'s watchers who drives it now. Where its hands went is
   * theirs alone: the list of the tabs says the Agent and its step, and
   * says it again where it `moved` to this tab. */
  const drive = (tab: Tab, driver: Driving, moved = false) => {
    const was = tab.driver
    tab.driver = driver
    tab.watch?.drive(driver)
    if (moved || was?.agent !== driver.agent || was.step !== driver.step)
      changed()
  }

  /** An Agent's call takes `tab`, for the step `step`: its cursor stays
   * where its hands went last, and the Agent is in it now: the tab it
   * was in is the answer. A Person's call shows nothing. */
  const steps = (tab: Tab, params: Fields, step: string) => {
    if (params.agent !== true) return
    const agent = text(params, "by")
    const at = tab.driver?.agent === agent ? tab.driver.at : undefined
    const was = here.get(agent)
    here.set(agent, tab)
    drive(tab, { agent, step, ...(at && { at }) }, was !== tab)
    return was
  }

  /** The cursor of the Agent that drives `tab`, going to `x`, `y` as
   * its hands do: they wait for it, unless it is there. */
  const pointer =
    (tab: Tab): Pointing =>
    async (x, y) => {
      const driver = tab.driver
      if (!driver || (driver.at?.x === x && driver.at?.y === y)) return
      drive(tab, { ...driver, at: { x, y } })
      await sleep(POINTING)
    }

  const start = async (folder: string, downloads: string, project: string) => {
    await quits.get(folder)
    const context = await chromium
      .launchPersistentContext(folder, {
        executablePath: options.chromium,
        headless: true,
        chromiumSandbox: options.sandbox ?? true,
        viewport: VIEWPORT,
        acceptDownloads: true,
        // Every permission a site asks for is refused: a machine has no
        // camera, place or program to give (ADR 0132, decision 4).
        permissions: [],
      })
      .catch((error: unknown) => {
        throw new Refusal({
          code: "internal",
          message: `Banda's browser for Agents did not start: ${messageOf(error)}`,
        })
      })
    // What a page copies itself reaches the Person who just acted there.
    await context.exposeBinding(COPYING, ({ page, frame }, text: unknown) =>
      copiedBy(page, frame, text)
    )
    await context.addInitScript(COPIES)
    await context.exposeBinding(TITLED, ({ page, frame }) => {
      const tab = pages.get(page)
      if (tab && frame === page.mainFrame()) retitled(tab)
    })
    await context.addInitScript(TITLES)
    // The page it starts with is no tab.
    await Promise.all(context.pages().map((page) => page.close()))
    const profile: Profile = {
      folder,
      project,
      context,
      tabs: new Map(),
      why: loads(context),
      downloads,
      opening: 0,
      block: blocking(context, blocker, log),
      quitting: undefined,
    }
    // A page a page opens is a tab too.
    context.on("page", (page) => keep(profile, page))
    // A Chromium that went by itself took its tabs with it.
    context.on("close", () => {
      clearTimeout(profile.quitting)
      for (const tab of [...profile.tabs.values()]) gone(tab)
      const kept = profiles.get(folder)
      void kept?.then((running) => {
        if (running === profile && profiles.get(folder) === kept)
          profiles.delete(folder)
      })
    })
    return profile
  }

  /** The Chromium with no profile, which lays Visuals' pages out
   * (laying.ts): started by the first, and closed a while after the
   * last is done. */
  let plain: Promise<Browser> | undefined
  let plainQuitting: NodeJS.Timeout | undefined
  let laying = 0
  const quitPlain = () => {
    clearTimeout(plainQuitting)
    const gone = plain
    plain = undefined
    return (
      gone
        ?.then((browser) => browser.close())
        .catch((error: unknown) =>
          log(`browser-driver: ${messageOf(error)}`)
        ) ?? Promise.resolve()
    )
  }
  /** Does `work` in that Chromium. */
  const inPlain = async <T>(work: (browser: Browser) => Promise<T>) => {
    clearTimeout(plainQuitting)
    laying += 1
    try {
      plain ??= chromium
        .launch({
          executablePath: options.chromium,
          headless: true,
          chromiumSandbox: options.sandbox ?? true,
        })
        .then((browser) => {
          // One that went by itself is started again by the next.
          browser.on("disconnected", () => {
            if (plain === started) plain = undefined
          })
          return browser
        })
      const started = plain
      started.catch(() => {
        if (plain === started) plain = undefined
      })
      const browser = await started.catch((error: unknown) => {
        throw new Refusal({
          code: "internal",
          message: `Banda's browser for Agents did not start: ${messageOf(error)}`,
        })
      })
      return await work(browser)
    } finally {
      laying -= 1
      if (laying === 0)
        plainQuitting = setTimeout(() => void quitPlain(), options.idle ?? IDLE)
    }
  }

  /** The Chromium of the profile in `folder`, started if it does not
   * run. */
  const profileOf = (folder: string, downloads: string, project: string) => {
    let profile = profiles.get(folder)
    if (!profile) {
      profile = start(folder, downloads, project)
      profiles.set(folder, profile)
      const mine = profile
      profile.catch(() => {
        if (profiles.get(folder) === mine) profiles.delete(folder)
      })
    }
    return profile
  }

  /** The tab's title at `url` as the browser has it, which asks its page
   * nothing: a blank page has none, and nor does one the browser has at
   * another host by now, whose title it is. Its history says both of the
   * page it shows, where the target names the one it still loads. */
  const titleAt = async (tab: Tab, url: string) => {
    const has = await historyOf(tab).catch(() => undefined)
    const now = has?.entries[has.currentIndex]
    return now && now.url !== "about:blank" && webHost(now.url) === webHost(url)
      ? now.title
      : ""
  }
  /** Where the tab was and is. */
  const historyOf = async (tab: Tab) => {
    const session = await tab.session()
    return twice(() => session.send("Page.getNavigationHistory"))
  }
  const infoOf = async (tab: Tab) => {
    const session = await tab.session()
    return (await session.send("Target.getTargetInfo")).targetInfo
  }

  /** Where `tab`'s page is: one that did not open, at the address asked
   * for, and why. */
  const placeOf = async (tab: Tab): Promise<Pick<Shown, "url" | "failed">> => {
    const { page, profile } = tab
    const url = page.url()
    const asked =
      url === ERROR_PAGE && (await infoOf(tab).catch(() => undefined))?.url
    return asked ? { url: asked, failed: profile.why(page, asked) } : { url }
  }

  const history = (tab: Tab) => ({
    canGoBack: async () => goesFrom(await historyOf(tab)).back,
    canGoForward: async () => goesFrom(await historyOf(tab)).forward,
  })

  const seen = async (tab: Tab) => {
    const { title } = await titled(tab.page, async () =>
      titleAt(tab, (await placeOf(tab)).url)
    )
    return { id: tab.id, url: (await placeOf(tab)).url, title }
  }

  /** The tab as the list of its profile's has it: with the Agent whose
   * call came to it last, and its step, and whether that Agent is in it
   * now; with its page's icon where the list asks for `icons`, the
   * Person's (#4343). */
  const listed = async (tab: Tab, icons: boolean) => ({
    ...(await seen(tab)),
    driver: tab.driver && { agent: tab.driver.agent, step: tab.driver.step },
    ...(tab.driver && here.get(tab.driver.agent) === tab && { here: true }),
    ...(icons && tab.icon && { icon: tab.icon }),
  })

  /** The tab as it is left. Whether the Person touched it is the
   * engine's to say, which hears each of their acts. */
  const left = async (tab: Tab, changed: Partial<Shown> = {}) => {
    const { id, page, dialogs } = tab
    const now = await shown(
      id,
      page,
      dialogs,
      () => titleAt(tab, page.url()),
      changed
    )
    return { ...now, ...(await placeOf(tab)) }
  }

  const open = async (params: Fields): Promise<Shown> => {
    const folder = resolve(text(params, "profile"))
    const downloads = resolve(text(params, "downloads"))
    const project = text(params, "project")
    const given = text(params, "url", true)
    const url = given === undefined ? undefined : addressOf(given)
    const profile = await profileOf(folder, downloads, project)
    profile.opening++
    clearTimeout(profile.quitting)
    try {
      profile.downloads = downloads
      await profile.block(params.blocker === true)
      const tab = keep(profile, await profile.context.newPage())
      const was = steps(tab, params, opening(url))
      if (!url) return await left(tab)
      try {
        await tab.page.goto(url, { waitUntil: "commit", timeout: ANSWERING })
      } catch (error) {
        // Its address may answer yet: the tab stays, still loading.
        if (timedOut(error)) return { ...(await left(tab)), loading: true }
        // A tab that went nowhere is no tab: the Agent hears why, and is
        // in the tab it was in still.
        await tab.page.close().catch(() => {})
        const agent = tab.driver?.agent
        if (
          agent &&
          was &&
          tabs.get(was.id) === was &&
          (here.get(agent) ?? tab) === tab
        ) {
          here.set(agent, was)
          changed()
        }
        throw new Unopened(error)
      }
      // A tab opened at an address has been nowhere before it: not at
      // the blank page Chromium made it with. One that keeps the blank
      // page behind it is a tab all the same.
      const session = await tab.session()
      const reset = () => session.send("Page.resetNavigationHistory")
      await twice(reset).catch(() => {})
      return await left(tab)
    } finally {
      profile.opening--
      rest(profile)
    }
  }

  const navigate = async (tab: Tab, to: string): Promise<Shown> => {
    const pending = tab.dialogs.current()
    if (pending) throw waitsFor(pending)
    const { page } = tab
    // Playwright says that a load failed before the page shows so.
    let shows = () => {}
    const showed = new Promise<void>((done) => (shows = done))
    const lands = (frame: Frame) => {
      if (frame === page.mainFrame() && frame.url() === ERROR_PAGE) shows()
    }
    page.on("framenavigated", lands)
    try {
      await unlessDialog(tab.dialogs, () =>
        go(page, { tab: tab.id, to }, history(tab))
      )
    } catch (error) {
      // What left the page as it was is refused: the page says the rest.
      if (!(error instanceof Unopened && error.shows)) throw error
      await Promise.race([showed, sleep(LANDING)])
    } finally {
      page.off("framenavigated", lands)
    }
    return left(tab)
  }

  const snapshot = async (tab: Tab): Promise<ReadTab> => {
    const { page } = tab
    const reading = await unlessDialog(tab.dialogs, () => read(page))
    const place = await placeOf(tab)
    if ("done" in reading) {
      tab.tree = reading.done.tree
      // Where it was read, not where it is by now: but for a page that did
      // not open, which says no address of its own.
      const { url } = reading.done
      const at = url === ERROR_PAGE ? place : { url }
      return { ...reading.done, ...at, dialog: null }
    }
    return {
      ...place,
      title: await titleAt(tab, place.url),
      tree: "",
      errors: [],
      dialog: reading.dialog,
    }
  }

  const screenshot = async (tab: Tab): Promise<Screenshot> => {
    const shot = await captured(tab.page, tab.dialogs, capture, "Try again.")
    return { tab: tab.id, title: await titleAt(tab, shot.url), ...shot }
  }

  /** Waits until what an act in `tab` before, a Person's or an Agent's,
   * may still open in its page is open: a file chooser that opens after
   * is not that act's (#4998). Refused where a Person acts on and on. */
  const rested = async (tab: Tab, cut?: AbortSignal) => {
    const late = Date.now() + RESTING
    const left = () => tab.done + opens - Date.now()
    while (left() > 0) {
      if (Date.now() > late)
        throw new Refusal({
          message:
            "Your Person acts in the page now: nothing was pressed and no file was given. Try again in a while.",
        })
      await sleep(left(), undefined, { signal: cut })
    }
  }

  /** Does `what` in `tab`, only while its page is at the host `checked`,
   * where the engine names the one it checked (#5737): a page that leaves
   * it as the hands go takes no key or click more. `pointed`, its Agent's
   * cursor goes where its hands do, for those who watch. */
  const acted = async (
    tab: Tab,
    what: ReturnType<typeof actOf>,
    { pointed, checked }: { pointed: boolean; checked?: string },
    cut?: AbortSignal
  ) => {
    const { page, dialogs, profile } = tab
    if (page.isClosed()) throw noTab(tab.id)
    const elsewhere = new AbortController()
    const looked = () => {
      if (checked !== undefined && hostAt(page.url()) !== checked)
        elsewhere.abort(wentElsewhere(tab.id))
    }
    const there = () => {
      looked()
      elsewhere.signal.throwIfAborted()
    }
    there()
    if (what.action === "dialog_accept" || what.action === "dialog_dismiss") {
      const theirs = byPerson(tab)
      await dialogs.answer(
        what.dialog ?? "",
        what.action === "dialog_accept",
        what.text
      )
      // What a Person's act asked first goes on as theirs.
      noted(tab, theirs)
      await sleep(SETTLING)
      if (page.isClosed()) throw noTab(tab.id)
      // The page runs again, unless its answer opened another dialog.
      const state = await unlessDialog(tab.dialogs, () =>
        page.evaluate(() => document.readyState).catch(() => "loading")
      )
      const place = await placeOf(tab)
      return {
        tab: tab.id,
        ...place,
        title: await titleAt(tab, place.url),
        loading: "done" in state && state.done !== "complete",
        moved: true,
        opened: [],
        download: null,
        touched: false,
        dialog: dialogs.current(),
      } satisfies Shown
    }
    const unasked = () => {
      const pending = dialogs.current()
      if (pending)
        throw waitsFor(pending, "Take a snapshot and answer it first.")
    }
    unasked()
    // Before what the act opens is counted: what others open meanwhile,
    // or the page of an act before, is not its own.
    if (what.action === "upload") {
      await rested(tab, cut)
      there()
      unasked()
    }
    const before = new Set(profile.tabs.keys())
    let download: string | null = null
    const downloading = (path: string) => (download = path)
    tab.downloading.add(downloading)
    // An upload ends with the act: one a dialog ended presses nothing more.
    const over = new AbortController()
    /** What ends the hands: the engine's cut, and the page's leaving. */
    const stops = [cut, checked !== undefined && elsewhere.signal].filter(
      (signal) => !!signal
    )
    let pressed = false
    let gave = false
    let moved: boolean
    try {
      const point = pointed && tab.watch ? pointer(tab) : undefined
      moved = await during(page, dialogs, async () => {
        // Looked at until the hands are done: a dialog ends the act before
        // them, and they go on once it is answered.
        page.on("framenavigated", looked)
        try {
          if (what.action === "upload")
            return await dialogs.give(what.files ?? [], {
              press: (until, sent) => {
                const click: Act = { ...what, action: "click" }
                return act(page, keyboard(page), click, point, until, () => {
                  acting(tab, null)
                  sent()
                  pressed = true
                })
              },
              giving: () => (gave = true),
              cut: AbortSignal.any([...stops, over.signal]),
            })
          // What the page copies on an Agent's act is no Person's.
          acting(tab, null)
          const until = stops.length ? AbortSignal.any(stops) : undefined
          return await act(page, keyboard(page), what, point, until)
        } finally {
          page.off("framenavigated", looked)
        }
      })
    } catch (error) {
      const closed = page.isClosed()
      const { aborted, reason } = elsewhere.signal
      const left = error === reason
      // What the hands refuse themselves was not done, nor given.
      if (error instanceof Refusal && !left) throw error
      if (what.action === "upload") {
        // What it pressed took the page away: it opened no chooser.
        if (!left || !pressed) throw error
        moved = true
      } else {
        if (!closed && !aborted) throw error
        // The act itself may have taken the page there: no conflict, which
        // says that nothing was done.
        const how = closed
          ? "the page closed"
          : `tab ${tab.id} went to another address meanwhile. Take a snapshot`
        throw new Refusal({
          code: "may_have_run",
          message: `It may have been done: ${how}.`,
        })
      }
    } finally {
      over.abort()
      tab.downloading.delete(downloading)
      noted(tab)
    }
    try {
      const opened: SeenTab[] = await Promise.all(
        [...profile.tabs.values()]
          .filter((other) => !before.has(other.id))
          .map(async (other) => ({
            ...(await seen(other)),
            driven: false,
            lent: false,
            place: "machine" as const,
          }))
      )
      return await left(tab, {
        moved,
        opened,
        download,
        ...(what.action === "upload" && !gave && { no_chooser: true }),
      })
    } catch (error) {
      if (what.action === "upload" && !gave) throw error
      // Whatever became of the page, it was done, or may have used the
      // files, and is not to be done again.
      const did = gave ? "The page was given the files" : "It was done"
      const closed = gave ? "and closed" : "and the page closed"
      throw new Refusal({
        code: "may_have_run",
        message: page.isClosed()
          ? `${did} ${closed}.`
          : `${did}, and then: ${messageOf(error)}`,
      })
    }
  }

  const waited = async (tab: Tab, wait: ReturnType<typeof waitOf>) => {
    const pending = tab.dialogs.current()
    if (pending) throw waitsFor(pending)
    await unlessDialog(tab.dialogs, () => waitFor(tab.page, wait))
    return left(tab)
  }

  /** The tab `params` names. */
  const named = (params: Fields) => {
    const id = tabOf(params)
    const tab = tabs.get(id)
    if (!tab) throw noTab(id)
    return tab
  }

  /** `work` in `tab`, once its calls before this one are done, until
   * `cut` ends it as the engine gives up on the call (#2023): what it
   * still does then holds the tab no more. */
  const inTurn = <A>(
    tab: Tab,
    cut: AbortSignal | undefined,
    work: () => Promise<A>
  ): Promise<A> => {
    const turn = tab.last.then(() => {
      cut?.throwIfAborted()
      return raced(work(), cut)
    })
    tab.last = turn.catch(() => {})
    return turn
  }

  /** `work` among `tab`'s watchers, once those who came or went before
   * are done: so none comes to a screencast that stops. */
  const viewing = <A>(tab: Tab, work: () => Promise<A>): Promise<A> => {
    const turn = tab.viewed.then(work)
    tab.viewed = turn.catch(() => {})
    return turn
  }

  /** Lays `tab`'s page out for `viewer`, unless it is so already. */
  const laid = async (tab: Tab, viewer: Viewer) => {
    if (JSON.stringify(viewer) === JSON.stringify(tab.layout)) return
    await layOut(tab.page, await tab.session(), viewer)
    tab.watch?.again()
    tab.layout = viewer
  }

  /** The watch `watch` of `tab` begins: the page is laid out for
   * `viewer`, as for whoever came last. The screencast starts with the
   * tab's first watcher. Not in the tab's turn: a call that waits there
   * holds up no watcher. One who only `looks` is sent its pictures and
   * changes nothing of the tab: its layout, its sharpness and its file
   * chooser stay as they are (#3418). */
  const begun = async (
    tab: Tab,
    watch: number,
    viewer: Viewer,
    looks: boolean
  ) => {
    const session = await tab.session()
    if (!looks) await laid(tab, viewer)
    tab.watch ??= await watched(
      session,
      tab.dialogs,
      () => tab.driver,
      (watch, event) => say(watch, event),
      () => tab.typing,
      (url) => tab.profile.why(tab.page, url)
    )
    if (tab.page.isClosed()) {
      gone(tab)
      throw noTab(tab.id)
    }
    // It stopped while that started: what stops it comes next.
    if (watching.get(watch) !== tab) return null
    tab.watch.add(watch)
    if (looks) return null
    tab.watch.sharpen(viewer.scale)
    tab.viewers.set(watch, viewer)
    // The Person watching answers the page's file chooser (#3559).
    void tab.dialogs.hold(true)
    void typed(tab)
    return null
  }

  /** The watch `watch` of `tab` ended. The screencast stops with the
   * tab's last watcher, and the page stays as it is laid out. While
   * others watch, it is laid out for the one of them that came last: a
   * desktop's Pane does not keep a phone's page once the phone went. */
  const ended = async (tab: Tab, watch: number) => {
    tab.viewers.delete(watch)
    if (!tab.watch) return null
    if (tab.watch.remove(watch)) {
      tab.watch = undefined
      tab.typing = false
      tab.pointer = undefined
      await tab.dialogs.hold(false)
      return null
    }
    const viewer = [...tab.viewers.values()].at(-1)
    // Those left only look: none answers a chooser.
    if (!viewer) return tab.dialogs.hold(false).then(() => null)
    // A tab that closed meanwhile is laid out for no one.
    await laid(tab, viewer).catch(() => {})
    tab.watch?.sharpen(viewer.scale)
    return null
  }

  /** What `expression`, which only reads, says of `tab`'s page; nothing
   * of a page that shows a dialog, is busy for `SAYING`, or went. */
  const said = async <A>(tab: Tab, expression: string) => {
    try {
      const session = await tab.session()
      const reading = await unlessDialog(tab.dialogs, () =>
        Promise.race([
          session.send("Runtime.evaluate", {
            expression,
            returnByValue: true,
            awaitPromise: true,
          }),
          sleep(SAYING).then(() => undefined),
        ])
      )
      if ("done" in reading) return reading.done?.result.value as A | undefined
    } catch {
      // A tab that closed says nothing.
    }
    return undefined
  }

  /** Tells `tab`'s watchers whether its page's focus is where one types
   * now, when that changed: a phone's Pane shows its keyboard then. What
   * moves the focus besides the Person's acts and a new page is heard at
   * their next act. */
  const typed = async (tab: Tab) => {
    if (!tab.watch) return
    const on = await said<boolean>(tab, TYPING)
    if (on === undefined || on === tab.typing || !tab.watch) return
    tab.typing = on
    tab.watch.typing(on)
  }

  /** `work` among the Person's acts in `tab`, once those before it are
   * done. Not in the tab's turn: an Agent's call that waits there holds
   * up no Person, and both may act. */
  const inHand = <A>(tab: Tab, work: () => Promise<A>): Promise<A> => {
    const turn = tab.acting.then(work)
    tab.acting = turn.catch(() => {})
    return turn
  }

  /** The Person answers the page's dialog as an Agent does, and the
   * page runs on for the acts after it (#3502). One answered already,
   * by an Agent or on another device, is refused in their words. Or
   * they answer its file chooser with files of this machine (#3559). */
  const answered = async (tab: Tab, answer: Answer, cut?: AbortSignal) => {
    if (answer.kind === "files")
      return tab.dialogs.choose(answer.chooser, answer.files ?? [], cut)
    const { dialog, accept, text } = answer
    return tab.dialogs.answer(dialog, accept, text).catch((error: unknown) => {
      throw error instanceof Refusal && error.code === "conflict"
        ? new Refusal({
            code: "conflict",
            message: "The page's dialog was answered already.",
          })
        : error
    })
  }

  /** What `page` copied itself, `text`, from `frame`: for the watch
   * that acted last, unless another site's frame copied it (#3544). */
  const copiedBy = (page: Page, frame: Frame, text: unknown) => {
    const tab = pages.get(page)
    const actor = tab?.actor
    if (actor?.watch == null || typeof text !== "string" || !text) return
    if (frame !== page.mainFrame() && !sameOrigin(frame.url(), page.url()))
      return
    if (Date.now() > actor.until || watching.get(actor.watch) !== tab) return
    actor.copied = true
    say(actor.watch, { kind: "copied", text: text.slice(0, COPIED) })
  }

  /** `watch`, or an Agent's (`null`), acts in `tab` now (#3544). */
  const acting = (tab: Tab, watch: number | null) => {
    tab.actor = { watch, until: Date.now() + ACTIVE, copied: false }
    noted(tab, watch !== null)
  }

  /** Something was done in `tab` now, for an upload after it (`rested`):
   * an act, or the answer to a dialog, which makes no one the actor.
   * `theirs`, what it opens is of a Person's act. */
  const noted = (tab: Tab, theirs = false) => {
    tab.done = Date.now()
    if (theirs) tab.pressed = tab.done
  }

  /** Whether a file chooser that opens in `tab` now is of a Person's
   * act, also where an Agent did something since. */
  const byPerson = (tab: Tab) =>
    tab.actor?.watch != null || Date.now() < tab.pressed + opens

  /** Does `inputs`, the Person's acts from the watch `watch`, in `tab`,
   * in order. The page is laid out for that watch first, when it is for
   * another: for the one who acted last. A dialog the page opens stops
   * it, and the acts left with it; one that answers it is done as the
   * Agent's answer is. Once the engine gave the call up (`cut`), the page
   * gets no answer and no file of it, nor what came after that in the same
   * call: the Person heard it failed, and may have chosen anew. Their
   * presses and keys go on, as in their own browser: a page left without a
   * release would hold on to its press (#5454). */
  const put = async (
    tab: Tab,
    watch: number,
    inputs: Input[],
    cut?: AbortSignal
  ) => {
    // An answer to what the page waits for first: it is no act in the
    // page, which is not laid out anew for it.
    while (inputs[0] && answers(inputs[0])) {
      const [answer, ...rest] = inputs
      const theirs = byPerson(tab)
      cut?.throwIfAborted()
      await answered(tab, answer, cut)
      noted(tab, theirs)
      inputs = rest
    }
    if (!inputs.length) return null
    const viewer = tab.viewers.get(watch)
    if (viewer && JSON.stringify(viewer) !== JSON.stringify(tab.layout))
      await viewing(tab, async () => {
        // It went meanwhile: the page is for those who stay.
        if (tab.viewers.get(watch) !== viewer) return
        // The last of them now, for when another goes.
        tab.viewers.delete(watch)
        tab.viewers.set(watch, viewer)
        await laid(tab, viewer)
        tab.watch?.sharpen(viewer.scale)
      })
    const session = await tab.session()
    let refocused = false
    let pointed = false
    let scrolled = false
    for (const input of inputs) {
      // An answer after an act in the page is to one gone by.
      if (answers(input)) break
      const copying = copies(input)
      const copied = copying ? await said<string>(tab, SELECTED) : ""
      if (activates(input)) acting(tab, watch)
      // A page may be long about a copy or cut, which is theirs till then.
      const copier = copying ? tab.actor : undefined
      if (copier) copier.until = Infinity
      try {
        const done = await unlessDialog(tab.dialogs, () =>
          dispatch(session, input, cut)
        )
        // A busy page hears it late.
        if (activates(input)) noted(tab, true)
        if ("dialog" in done) break
        if (copier && !copier.copied) await said(tab, ANSWERED)
      } finally {
        if (copier) copier.until = Date.now() + ACTIVE
      }
      // A page that copied on the keys itself said what it copied.
      if (copied && !copier?.copied)
        say(watch, { kind: "copied", text: copied })
      refocused ||= refocuses(input)
      const at = pointsAt(input)
      if (at) {
        tab.pointer = at
        pointed = true
      }
      scrolled ||= input.kind === "wheel"
    }
    if (refocused) await typed(tab)
    if (pointed) shaped(tab)
    // A scroll goes on after its wheel, smoothly.
    if (scrolled) setTimeout(() => shaped(tab), SCROLLING)
    return null
  }

  /** Says `tab`'s page set its title, `RETITLING` after, and once more
   * where it set another meanwhile: its watches read it then (#4238). */
  const retitled = (tab: Tab) => {
    if (tab.retitling) {
      tab.retitling.again = true
      return
    }
    const retitling = (tab.retitling = { again: false })
    void sleep(RETITLING).then(() => {
      tab.retitling = undefined
      if (!tabs.has(tab.id)) return
      changed()
      tab.watch?.titled()
      if (retitling.again) retitled(tab)
    })
  }

  /** Reads `tab`'s page's icon as its page loaded: the first of the
   * icons it names, and then `/favicon.ico`, that is one (`iconAt`); and
   * says the tabs changed where it is another (#4343). A later load's
   * read wins over this one. */
  const iconed = async (tab: Tab) => {
    const asked = ++tab.iconing
    const named = await tab.page
      .evaluate((most) => {
        const links = document.querySelectorAll<HTMLLinkElement>(
          'link[rel~="icon" i]'
        )
        const named = [...links].map((link) => link.href).filter(Boolean)
        const web =
          location.protocol === "http:" || location.protocol === "https:"
        return [
          ...named.slice(0, most - 1),
          ...(web ? [new URL("/favicon.ico", location.href).href] : []),
        ]
      }, ICONS_TRIED)
      .catch(() => [])
    let icon: string | undefined
    for (const one of named) {
      icon = await iconAt(one)
      if (icon) break
    }
    if (asked !== tab.iconing || !tabs.has(tab.id) || icon === tab.icon) return
    tab.icon = icon
    changed()
  }

  /** Tells `tab`'s watchers the pointer's shape where the Person's
   * pointer is, once every `SHAPING` at most, and once more after its
   * last move (#2023). */
  const shaped = (tab: Tab) => {
    // A phone's Pane has no pointer, and its page another scale.
    if (!tab.watch || !tab.pointer || tab.layout?.phone) return
    if (tab.shaping) {
      tab.shaping.again = true
      return
    }
    const shaping = (tab.shaping = { again: false })
    void (async () => {
      const at = tab.pointer!
      const word = await said<string>(tab, shapeAt(at.x, at.y))
      if (word !== undefined) tab.watch?.pointer(shapeOf(word))
      await sleep(SHAPING)
      tab.shaping = undefined
      if (shaping.again) shaped(tab)
    })()
  }

  /** Decodes what `method` needs of `params` now, as the call comes, and
   * takes its place in its tab's turn; the work itself comes later,
   * until `cut` ends it. */
  const begin = (
    method: string,
    params: Fields,
    cut?: AbortSignal
  ): Promise<unknown> => {
    switch (method) {
      case "open":
        text(params, "by")
        return open(params)
      case "navigate": {
        const tab = named(params)
        const to = text(params, "to")
        text(params, "by")
        if (!HISTORY.has(to)) addressOf(to)
        return inTurn(tab, cut, async () => {
          steps(tab, params, goingTo(to))
          // A load given up on stops, as the browser's Stop does: sent as
          // the cancel comes, before the tab's next call begins, so no
          // page the Agent asked for comes over what follows.
          const session = cut && (await tab.session().catch(() => undefined))
          cut?.throwIfAborted()
          const stop = () =>
            void session?.send("Page.stopLoading").catch(() => {})
          cut?.addEventListener("abort", stop, { once: true })
          try {
            return await navigate(tab, to)
          } finally {
            cut?.removeEventListener("abort", stop)
          }
        })
      }
      case "snapshot": {
        const tab = named(params)
        text(params, "by")
        return inTurn(tab, cut, () => {
          steps(tab, params, READING)
          return snapshot(tab)
        })
      }
      case "screenshot": {
        const tab = named(params)
        text(params, "by")
        return inTurn(tab, cut, () => {
          steps(tab, params, READING)
          return screenshot(tab)
        })
      }
      case "act": {
        const what = actOf(params)
        const tab = named(params)
        text(params, "by")
        const checked = checkedOf(params)
        const pointed = params.agent === true
        return inTurn(tab, cut, () => {
          steps(tab, params, stepOf(tab.tree, what))
          return acted(tab, what, { pointed, checked }, cut)
        })
      }
      case "wait_for": {
        const wait = waitOf(params)
        const tab = named(params)
        text(params, "by")
        return inTurn(tab, cut, () => {
          steps(tab, params, stepOf(tab.tree, wait))
          return waited(tab, wait)
        })
      }
      case "tabs": {
        const folder = resolve(text(params, "profile"))
        const profile = profiles.get(folder)
        if (!profile) return Promise.resolve([])
        return profile.then(
          ({ tabs }) =>
            Promise.all(
              [...tabs.values()].map((tab) =>
                listed(tab, params.icons === true)
              )
            ),
          () => []
        )
      }
      case "where": {
        const tab = named(params)
        return Promise.resolve({
          url: tab.page.url(),
          profile: tab.profile.folder,
        })
      }
      case "close": {
        // Not in its tab's turn: closing a tab ends what waits in it.
        const tab = named(params)
        // Who closes it wants its files gone (#5432).
        tab.opener = undefined
        return tab.page.close().then(() => null)
      }
      case "watch": {
        const tab = named(params)
        const watch = countOf(params, "watch")
        const viewer = layoutFor(viewerOf(params))
        const looks = params.looks === true
        if (watching.has(watch))
          throw invalid(`The watch ${watch} is open already.`)
        watching.set(watch, tab)
        return viewing(tab, () => begun(tab, watch, viewer, looks)).catch(
          (error: unknown) => {
            watching.delete(watch)
            throw tab.page.isClosed() ? noTab(tab.id) : error
          }
        )
      }
      case "input": {
        const tab = named(params)
        const watch = countOf(params, "watch")
        const inputs = inputsOf(params)
        if (watching.get(watch) !== tab)
          throw new Refusal({
            message: `The watch ${watch} is none of tab ${tab.id}'s.`,
          })
        return inHand(tab, () => put(tab, watch, inputs, cut))
      }
      case "watched": {
        // A watch that ended has no frame to ack.
        const watch = countOf(params, "watch")
        const frame = countOf(params, "frame")
        const tab = watching.get(watch)
        if (tab?.id === tabOf(params)) tab.watch?.ack(watch, frame)
        return Promise.resolve(null)
      }
      case "unwatch": {
        // A watch that ended already has nothing to stop.
        const watch = countOf(params, "watch")
        const tab = watching.get(watch)
        if (!tab) return Promise.resolve(null)
        watching.delete(watch)
        return viewing(tab, () => ended(tab, watch))
      }
      case "heights":
        return inPlain((browser) => measureVisual(browser, params))
      case "lay_out":
        return inPlain((browser) => checkVisual(browser, params))
      default:
        throw invalid(`The driver has no method "${method}".`)
    }
  }

  return {
    call: async (method, params, cut) => {
      try {
        return await begin(method, params, cut)
      } catch (error) {
        throw refusal(error)
      }
    },
    close: async () => {
      clearTimeout(changing)
      follower = () => {}
      keeper = () => {}
      const starting = [...profiles.values()]
      await Promise.all(starting.map((profile) => profile.then(quit, () => {})))
      await Promise.all([...quits.values(), quitPlain()])
    },
    hears: (heard) => {
      say = heard
    },
    follows: (heard) => {
      follower = heard
    },
    keeps: (heard) => {
      keeper = heard
    },
  }
}
