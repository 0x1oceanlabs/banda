/**
 * What Banda's tools for Agents do with a tab's page besides the hands'
 * actions (ADR 0029, decision 2): take it to an address, read it, wait
 * for it to load, and see what an action started. One home for the
 * window's tabs and the driver's: each gives its own page, dialogs and
 * history.
 */
import { setTimeout as sleep } from "node:timers/promises"
import type { Navigate, ReadTab, Shown } from "@banda/contract/browser"
import type { Frame, Page } from "playwright-core"
import type { Dialogs } from "./dialogs"
import { hidden, secrets, timedOut } from "./hands"
import { messageOf, Refusal } from "./refusal"

/** How long an address has to answer, and its page then to load: the
 * engine waits 40 s for both (ADR 0029, decision 2). */
export const ANSWERING = 15_000
export const LOADING = 15_000
/** How long an action's page has to start what it starts: a new address,
 * a tab, a dialog, a download. */
export const SETTLING = 300

/** Where `browser_navigate` goes in a tab's history, not to an address. */
export const HISTORY = new Set(["back", "forward", "reload"])

/** Where a tab's history goes from its page, as Chromium's
 * `Page.getNavigationHistory` answers. A blank page is nowhere: a tab
 * opened at an address may keep the blank page it began on, or not, as
 * its first load raced it (#3502). */
export const goesFrom = ({
  currentIndex,
  entries,
}: {
  currentIndex: number
  entries: { url: string }[]
}) => {
  const somewhere = (entry: { url: string }) => entry.url !== "about:blank"
  return {
    back: entries.slice(0, currentIndex).some(somewhere),
    forward: entries.slice(currentIndex + 1).some(somewhere),
  }
}

/** Whether a tab has somewhere to go back or forward to. */
export type History = {
  canGoBack(): boolean | Promise<boolean>
  canGoForward(): boolean | Promise<boolean>
}

const nowhere = (tab: number, to: string) =>
  new Refusal({ message: `Tab ${tab} has nowhere to go ${to}.` })

/** Chromium's name of the error in `said`, as `ERR_CONNECTION_REFUSED`,
 * if it has one. */
export const errorIn = (said: string) => /net::(ERR_\w+)/.exec(said)?.[1]

/** Chromium's name of a load that was stopped, or became a download: the
 * page stays where it was. */
export const STOPPED = "ERR_ABORTED"

/** Chromium's name of a request a blocker stopped. */
const BY_BLOCKER = "ERR_BLOCKED_BY_CLIENT"

/** An address that did not open, in one sentence: Chromium's name of the
 * error, or the first line Playwright says, without how it tried. */
export class Unopened extends Refusal {
  /** Whether the page shows that it did not open. */
  readonly shows: boolean
  constructor(error: unknown) {
    const said = messageOf(error)
    const name = errorIn(said)
    // Playwright names where the page went instead, which may be a site
    // the Agent may hear nothing of.
    const why = /interrupted by another navigation/.test(said)
      ? "the page went to another meanwhile"
      : (name ?? said.split("\n")[0]!.replace(/^page\.\w+: /, ""))
    super({ message: `The address did not open: ${why}.` })
    this.shows = name !== undefined && name !== STOPPED
  }
}

/** Takes `page` where `to` says, once its address answered. */
export async function go(page: Page, { tab, to }: Navigate, history: History) {
  const options = { waitUntil: "commit", timeout: ANSWERING } as const
  try {
    if (to === "back") {
      if (!(await history.canGoBack())) throw nowhere(tab, to)
      await page.goBack(options)
    } else if (to === "forward") {
      if (!(await history.canGoForward())) throw nowhere(tab, to)
      await page.goForward(options)
    } else if (to === "reload") await page.reload(options)
    else await page.goto(to, options)
  } catch (error) {
    if (error instanceof Refusal) throw error
    if (!timedOut(error)) throw new Unopened(error)
    throw new Refusal({
      code: "may_have_run",
      message: `Tab ${tab}'s address did not answer within ${ANSWERING / 1000} s, and may still.`,
    })
  }
}

/** Whether `page` still loads once it had `LOADING` to. A dialog stops
 * loading and scripts, one a load event opened too: it ends the wait. */
async function loading(page: Page, dialogs: Dialogs): Promise<boolean> {
  const next = dialogs.watch()
  try {
    if (dialogs.current()) return false
    return await Promise.race([
      page.waitForLoadState("load", { timeout: LOADING }).then(
        () => false,
        (error) => {
          if (timedOut(error)) return true
          throw error
        }
      ),
      next.opened.then(() => false),
    ])
  } finally {
    next.stop()
  }
}

/** The address of `page` and the title it had there, as `title` reads
 * it: never another page's, as one that went on meanwhile, nor the
 * address of the next, which Playwright says of a page it leaves. A page
 * that keeps going on has none. */
export async function titled(
  page: Page,
  title: () => string | Promise<string>
) {
  for (let tries = 0; tries < 3; tries++) {
    const url = page.url()
    const said = await title()
    if (page.url() === url && !/^Loading [\w-]+:/.test(said))
      return { url, title: said }
  }
  return { url: page.url(), title: "" }
}

/** Where the tab `tab` is once its `page` loaded, or `LOADING` passed,
 * and what `changed`. While a dialog stops the page its title is the
 * browser's, `title`, not the page's own. Whether the Person touched it
 * is its holder's to say. */
export async function shown(
  tab: number,
  page: Page,
  dialogs: Dialogs,
  title: () => string | Promise<string>,
  changed: Partial<Shown> = {}
): Promise<Shown> {
  const still = await loading(page, dialogs)
  const dialog = dialogs.current()
  return {
    tab,
    ...(await titled(page, dialog ? title : () => page.title())),
    loading: still,
    moved: false,
    opened: [],
    download: null,
    touched: false,
    ...changed,
    dialog,
  }
}

/** The site of a web page's address, a `blob:`'s own site's too; none of
 * any other. */
const webSite = (url: string) => {
  const site = URL.parse(url)?.origin
  return site?.startsWith("http") ? new URL(site) : undefined
}

/** Its host with its port, as one page's is told from another's. */
export const webHost = (url: string) => webSite(url)?.host

/** The host of a web page at `url`, as the engine finds it (`site.rs`),
 * which asks of its site (ADR 0029, decision 7, B): with no port, and
 * empty for this computer's own pages, which never ask, and for a page
 * not of the web. */
export const hostAt = (url: string) => {
  const host = webSite(url)?.hostname ?? ""
  return ["localhost", "127.0.0.1", "[::1]"].includes(host) ? "" : host
}

/** What `reading` read of `page`: refused where the page was at more than
 * one host meanwhile, there and back too, as what was read may be of
 * another site than the answer names, one the Person denied among them.
 * Off the web, as on Chromium's page of a load that failed, is a place
 * like a host, but for the blank page a tab starts on. */
async function atOneHost<T>(page: Page, reading: () => Promise<T>) {
  const hosts = new Set<string>()
  const seen = (url: string) => {
    if (url !== "about:blank" || hosts.size > 0)
      hosts.add(webHost(url) ?? "off the web")
  }
  const navigated = (frame: Frame) => {
    if (frame === page.mainFrame()) seen(frame.url())
  }
  seen(page.url())
  page.on("framenavigated", navigated)
  try {
    const read = await reading()
    seen(page.url())
    if (hosts.size > 1)
      throw new Refusal({
        code: "conflict",
        message:
          "The page went to another site while it was read. Take a new snapshot.",
      })
    return read
  } finally {
    page.off("framenavigated", navigated)
  }
}

/** `page` as a snapshot reads it: its tree with its refs and its secret
 * fields' values hidden, and its errors since the last one. */
export async function read(page: Page): Promise<Omit<ReadTab, "dialog">> {
  const said = await atOneHost(page, () => readNow(page))
  // Playwright keeps the last 200 of each: cleared, the next snapshot
  // says the new ones, and those of a read that was refused.
  await Promise.all([page.clearConsoleMessages(), page.clearPageErrors()])
  return said
}

async function readNow(page: Page): Promise<Omit<ReadTab, "dialog">> {
  const [{ title }, tree, values, messages, thrown] = await Promise.all([
    titled(page, () => page.title()),
    page.ariaSnapshot({ mode: "ai" }),
    secrets(page),
    page.consoleMessages(),
    page.pageErrors(),
  ])
  const said = messages
    .filter((message) => message.type() === "error")
    .map((message) => message.text())
  // What a blocker stopped (blocker.ts) is said in a line, not one each.
  const kept = said.filter((text) => errorIn(text) !== BY_BLOCKER)
  const stopped = said.length - kept.length
  const errors = [
    ...kept,
    ...(stopped
      ? [`An ad blocker stopped requests of this page: ${stopped}`]
      : []),
    ...thrown.map((error) => error.message),
  ]
  return { url: page.url(), title, tree: hidden(tree, values), errors }
}

/** Does `acting` in `page`, and gives it `SETTLING` to start what it
 * starts; whether the page went to another address meanwhile. A dialog
 * the action opens stops the page, and the action with it: the dialog is
 * its answer, and the wait ends with it. */
export async function during(
  page: Page,
  dialogs: Dialogs,
  acting: () => Promise<void>
): Promise<boolean> {
  let moved = false
  const navigated = (frame: Frame) => {
    if (frame === page.mainFrame()) moved = true
  }
  const dialog = dialogs.watch()
  page.on("framenavigated", navigated)
  try {
    const done = acting()
    done.catch(() => {})
    // A stopped page starts nothing more.
    if (!(await Promise.race([done, dialog.opened]))) await sleep(SETTLING)
  } finally {
    dialog.stop()
    page.off("framenavigated", navigated)
  }
  return moved
}
