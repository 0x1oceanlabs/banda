/**
 * The browser's tabs, as main sees them: the pages Banda's page attached
 * (ADR 0013), which the Person lent a Thread, and which Banda's hands
 * act in now. Each is the Person's: an Agent's own tabs are the
 * machine's (ADR 0132, slice 4), and it reaches one here only while the
 * Person lends it its Thread (ADR 0083, decision 4). Extensions and
 * Banda's tools for Agents read them here; an extension opens one
 * through the Pane in front, and closes or shows one through its Pane.
 */
import { randomUUID } from "node:crypto"
import type { Participant, ProjectId } from "@banda/contract"
import type { Lending } from "@banda/contract/browser"
import {
  BROWSER_BRIDGE,
  type BrowserNews,
  type Lend,
} from "@banda/browser-pane/desktop"
import {
  Context,
  Deferred,
  Effect,
  Layer,
  Option,
  PubSub,
  Stream,
} from "effect"
import { type WebContents, webContents } from "electron"
import { Refused, tellPage, Window } from "@banda/desktop-kit"
import { noTab as missing } from "@banda/browser-driver"
import { asRefused } from "./refused"

/** How long a Pane has to make a tab it was asked for. */
const CREATING = "10 seconds"

/** A tab asked for: at `url`, blank when left out, in the window of the
 * page `by`, a Pane's own too (#4889), in the Pane in front there; in
 * Banda's with none, or one gone. */
export type Creating = { url?: string; by?: WebContents }

/** News of a tab, by its page. */
type TabNews = Extract<BrowserNews, { from: number }>

/** A tab's page attached, or went. */
export type Change = { kind: "attached" | "gone"; page: WebContents }

/** A lend of `page` that began, or ended and how, as its page was
 * titled `title` then. */
export type LendChange = {
  page: WebContents
  lend: Lend
  lending: Lending
  title: string
}

/** A tab no call may name: one there is not, or one outside its reach. */
export const noTab = (tab: number) => asRefused(missing(tab))

export class Tabs extends Context.Service<
  Tabs,
  {
    /** The tabs' pages now, in the order they attached. */
    all(): WebContents[]
    /** Each tab's page that attaches or goes, from when it runs. */
    readonly changes: Stream.Stream<Change>
    /** Banda's page attached `page`: a tab's, until it goes. */
    attached(page: WebContents): void
    /**
     * The tabs a call of `by` in `project` may see and drive: those the
     * Person lent the Thread of `by` (ADR 0083, decision 4). No other tab
     * is in its reach.
     */
    seen(project: ProjectId, by: Participant): WebContents[]
    /**
     * Lends the tab whose page has the ID `page` to the Thread `to`
     * names, by the Person's gesture; or takes it back, with none. A tab
     * is lent to one Thread at a time: lent to another, it is first taken
     * back. Refused for a page that is no tab.
     */
    lend(page: number, to: Lend | null): Effect.Effect<void, Refused>
    /** The lend of `page`; none while it is not lent. */
    lentTo(page: WebContents): Lend | undefined
    /** The session of the Thread of `agent` ended, or with none, every
     * Thread's, as the engine they ran in did: their lends end. */
    ended(agent?: string): void
    /** Banda's hands act in the tab of `tab` until the return is called:
     * the input its page hears meanwhile is theirs, not the Person's. */
    hands(tab: number): () => void
    /** Whether Banda's hands act in the tab of `tab` now. */
    byHands(tab: number): boolean
    /** Each lend that begins or ends, from when it runs. A lend ends as
     * the Person takes it back, its tab closes, or its Thread's session
     * ends (ADR 0083, decision 4). */
    readonly lends: Stream.Stream<LendChange>
    /** Asks for a tab, as `asked` says. Its page, once made. */
    create(asked?: Creating): Effect.Effect<WebContents, Refused>
    /** A Pane made the page, by its ID, for the tab asked for with
     * `request`; or none, when it could not. */
    created(request: string, page: number | null): Effect.Effect<void>
    /** Tells the Panes `news` of their tabs: that of a tab in the window
     * that holds its page, Banda's or a Pane's own (#4887). */
    tell(news: TabNews): void
  }
>()("banda/Tabs") {
  static readonly layer = Layer.effect(Tabs)(
    Effect.gen(function* () {
      const window = yield* Window
      const pages = new Set<WebContents>()
      const changed = yield* PubSub.unbounded<Change>()
      /** The tabs the Person lent a Thread, each with its lend: only
       * their gesture adds one (ADR 0083, decision 4). */
      const lent = new Map<WebContents, Lend>()
      const lendChanges = yield* PubSub.unbounded<LendChange>()
      /** How many acts of Banda's hands run in each tab now. */
      const acting = new Map<number, number>()
      /** Tabs asked for, until a Pane made their pages. */
      const creating = new Map<string, Deferred.Deferred<number | null>>()
      const publish = (change: Change) => PubSub.publishUnsafe(changed, change)
      const tell = (news: TabNews) =>
        tellPage(windowOf(pageOf(news.from)), BROWSER_BRIDGE.listen, news)
      /** Says `lending` of `lend`, the lend of `page`: to its Pane, unless
       * the page went, and to what follows the lends. */
      const said = (page: WebContents, lend: Lend, lending: Lending) => {
        const gone = page.isDestroyed()
        if (!gone)
          tell({
            kind: "lent",
            from: page.id,
            lend: lending === "lent" ? lend : null,
          })
        const title = gone ? "" : page.getTitle()
        PubSub.publishUnsafe(lendChanges, { page, lend, lending, title })
      }
      /** The lend of `page` ends, `how`. */
      const end = (page: WebContents, how: Exclude<Lending, "lent">) => {
        const lend = lent.get(page)
        if (!lend) return
        lent.delete(page)
        said(page, lend, how)
      }

      return {
        all: () => [...pages],
        changes: Stream.fromPubSub(changed),
        attached: (page) => {
          pages.add(page)
          publish({ kind: "attached", page })
          page.once("destroyed", () => {
            pages.delete(page)
            end(page, "closed")
            publish({ kind: "gone", page })
          })
        },
        seen: (project, by) =>
          [...pages].filter((page) => {
            const lend = lent.get(page)
            return (
              by.kind === "agent" &&
              lend?.agent === by.id &&
              lend.project === project
            )
          }),
        lend: (id, to) =>
          Effect.suspend(() => {
            const page = [...pages].find((each) => each.id === id)
            if (!page || page.isDestroyed())
              return Effect.fail(
                new Refused({ message: "Only a tab of yours is lent." })
              )
            if (lent.get(page)?.agent === to?.agent) return Effect.void
            end(page, "back")
            if (!to) return Effect.void
            lent.set(page, to)
            said(page, to, "lent")
            return Effect.void
          }),
        lentTo: (page) => lent.get(page),
        ended: (agent) => {
          for (const [page, lend] of [...lent])
            if (agent === undefined || lend.agent === agent)
              end(page, "session")
        },
        hands: (tab) => {
          acting.set(tab, (acting.get(tab) ?? 0) + 1)
          let done = false
          return () => {
            if (done) return
            done = true
            const left = (acting.get(tab) ?? 1) - 1
            if (left > 0) acting.set(tab, left)
            else acting.delete(tab)
          }
        },
        byHands: (tab) => acting.has(tab),
        lends: Stream.fromPubSub(lendChanges),
        create: ({ url = "about:blank", by } = {}) =>
          Effect.gen(function* () {
            const request = randomUUID()
            const made = yield* Deferred.make<number | null>()
            creating.set(request, made)
            tellPage(
              windowOf(by) ?? window.now()?.webContents,
              BROWSER_BRIDGE.listen,
              { kind: "create", request, url }
            )
            const id = yield* Deferred.await(made).pipe(
              Effect.timeoutOption(CREATING),
              Effect.ensuring(Effect.sync(() => creating.delete(request)))
            )
            const page = pageOf(Option.getOrNull(id))
            if (!page || !pages.has(page))
              return yield* new Refused({
                message: "No browser in Banda could open the tab.",
              })
            return page
          }),
        created: (request, page) =>
          Effect.suspend(() => {
            const made = creating.get(request)
            return made ? Deferred.succeed(made, page) : Effect.void
          }),
        tell,
      }
    })
  )
}

/** The browser's page of `id`; none for any other web contents. */
export function pageOf(id: number | null): WebContents | undefined {
  const page = id === null ? undefined : webContents.fromId(id)
  return page && !page.isDestroyed() && page.getType() === "webview"
    ? page
    : undefined
}

/** The page of the window that holds the browser's `page`, Banda's or a
 * Pane's own (#4887); none once either is gone. */
export function windowOf(page: WebContents | undefined): WebContents | null {
  const its = page?.hostWebContents
  return its && !its.isDestroyed() ? its : null
}
