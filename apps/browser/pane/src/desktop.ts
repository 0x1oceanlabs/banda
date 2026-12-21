/**
 * What Banda's desktop and the browser Pane say to each other
 * (client/desktop/src/browser.ts): the profiles pages live in, the keys the
 * desktop takes from them, and the bridge on `window.banda.browser`.
 */
import type { ProjectId } from "@banda/contract"
import { type HostOf, invoke, push, send } from "@banda/contract/bridge"
import type { Dialog, Tabs } from "@banda/contract/browser"

import type { Key, Mod, Pressed } from "@banda/ui/lib/keys"

export { isModKey, type Pressed } from "@banda/ui/lib/keys"
export { taken } from "./keys"
export { passSwipes } from "./passes"

/** What the row shows of a page's address: its site, without `www.`. */
export function siteOf(address: string): string {
  try {
    const url = new URL(address)
    if (url.protocol === "http:" || url.protocol === "https:") {
      return url.host.replace(/^www\./, "")
    }
    if (url.protocol === "about:") return address
    return url.protocol === "file:"
      ? decodeURIComponent(url.pathname.split("/").pop() || url.pathname)
      : url.protocol.slice(0, -1)
  } catch {
    return address
  }
}

/** The Person's profile, which every tab of theirs shares (ADR 0013,
 * decision 2). */
export const PARTITION = "persist:browser"

/** The addresses a page of the browser loads: the web, a blank page and
 * the Person's files. */
export function opens(url: string): boolean {
  return /^(https?|about|file):/i.test(url)
}

/** The sandboxed preload's one call that waits for an answer: `prompt`'s. */
export const PROMPT_CHANNEL = "banda:browser-prompt"

/** A page's sideways swipe it has no use for, to main: how far a wheel
 * event of it went, sideways and down, in the page's pixels
 * (`passSwipes`). */
export const SWIPE_CHANNEL = "banda:browser-swipe"

/** A wheel event's part of a swipe: how far, each way, in pixels. */
export type Swiped = { deltaX: number; deltaY: number }

/** A download, as the row shows it while it runs and once it ended. */
export type Download = {
  id: string
  name: string
  /** Where it is saved, in the Person's Downloads. */
  path: string
  received: number
  /** Its size; 0 when the site does not say. */
  total: number
  state: "running" | "done" | "failed"
}

/**
 * What the desktop tells the browser of its pages, each by the ID of the
 * page's web contents (`<webview>`'s `getWebContentsId()`).
 */
export type BrowserNews =
  | { kind: "dialog"; from: number; dialog: Dialog | null }
  /** A page opens another in a tab of its own, as a link with Ctrl does. */
  | { kind: "open"; from: number; url: string; background: boolean }
  /** A page's icon, as a data URL: Banda's page shows no other images. */
  | { kind: "icon"; from: number; icon: string }
  /** This run's downloads, the latest last, as one starts, goes on or
   * ends: they are the profile's, so every window hears them, and as a
   * Pane says its keys, its window those before it. */
  | { kind: "downloads"; downloads: readonly Download[] }
  /** The Person's own tab would download `file`, a local file Chromium
   * will not show, as a `.ts`, at `url` (#2763): nothing is saved, and
   * the tab's Pane shows it in Banda where it can, or else downloads it
   * again from the tab, which saves it. */
  | { kind: "file"; from: number; file: string; url: string }
  /** The Person's own tab begins to download what `url` answered, its
   * first address: where the tab was given it, it goes back to what it
   * showed (#3366). */
  | { kind: "downloading"; from: number; url: string }
  /** An extension opens a tab. A Pane takes it, and answers `created`
   * with its page's ID. */
  | { kind: "create"; request: string; url: string }
  /** An extension shows a tab, or closes one. */
  | { kind: "select"; from: number }
  | { kind: "close"; from: number }
  /** Banda's hands hold the tab for an Agent, through its own socket, or
   * no longer do. */
  | { kind: "driven"; from: number; driven: boolean }
  /** A Thread's Agent drives the tab with Banda's tools, by its ID: the
   * step it takes, and where its hands went last; or none does now (ADR
   * 0029, decision 4). */
  | { kind: "driver"; from: number; driver: Driver | null }
  /** The Threads that wait for the Person on the tab (ADR 0029,
   * decision 6). */
  | { kind: "waits"; from: number; waits: readonly Wait[] }
  /** The tab's lend now, or none (ADR 0083, decision 4). */
  | { kind: "lent"; from: number; lend: Lend | null }

/**
 * A lend of one of the Person's tabs (ADR 0083, decision 4): the Thread it
 * is lent to, by its Agent, whose calls alone reach the tab; and that
 * Thread and its Project, where the Thread's line of it goes.
 */
export type Lend = { agent: string; thread: string; project: ProjectId }

/** An extension's button, as Chrome's `action` says it, for every tab and
 * for some tabs alone (electron-chrome-extensions' `getState`). */
export type Action = ActionLook & {
  id: string
  tabs: Partial<Record<string, ActionLook>>
}

export type ActionLook = {
  title?: string
  /** The popup's page, from the extension's folder or a whole address. */
  popup?: string
  /** The badge's words and colour. */
  text?: string
  color?: string
  /** Changes when the icon does, to fetch it again. */
  iconModified?: number
}

/** A Thread that drives a tab, by its Agent: the step it takes, and
 * where its hands went last, in the page's CSS pixels from the top left
 * corner of its view. */
export type Driver = { agent: string; step: string; at?: Point }
export type Point = { x: number; y: number }

/**
 * A Thread that waits for the Person on a tab, by its Agent, and why (ADR
 * 0029, decision 6). Its calls on the tab are refused until the Person
 * answers. It `asked` the Person since then: one they stopped asks once
 * it calls there again and is refused; one that handed the tab over asks
 * at once. A new site waits too, in a later step.
 */
export type Wait = { agent: string; asked?: number } &
  /** The Person stopped it there; they let it drive again. */
  (
    | { reason: "stopped" }
    /** It handed the tab to the Person for a step that is theirs, `why`;
     * they hand it back once done. */
    | { reason: "handoff"; why: string }
    /** It may not use `site` yet; the Person says whether it may. */
    | { reason: "site"; site: string }
  )

/** The Person's answer to whether a Thread may use a site: for it, until
 * Banda restarts; or for every Agent, written in `browser.toml`. */
export type SiteAnswer = "once" | "always" | "deny"

/** A place in Banda's window, in its page's pixels. */
export type Box = { x: number; y: number; width: number; height: number }

/** The extensions' buttons. */
export type Actions = { actions: Action[] }

/**
 * The browser's part of the desktop bridge, on `window.banda.browser`
 * (ADR 0028). The window's table takes it in, which names its leaves
 * (client/desktop/src/bridge.ts).
 */
export const BROWSER_BRIDGE = {
  /** Writes where the tabs are into `browser.toml`; the look brings it back. */
  tabs: invoke<[where: Tabs]>(),
  /** Shows a finished download in its folder. */
  reveal: send<[path: string]>(),
  /** Calls `listener` with each piece of news; returns how to stop. */
  listen: push<BrowserNews>(),
  /** The page the Person looks at, for the extensions' active tab. */
  shown: send<[contents: number]>(),
  /** The page made for a `create`; none when no browser could take it. */
  created: send<[request: string, contents: number | null]>(),
  /** Answers the current page dialog, by its ID. */
  dialog:
    invoke<[contents: number, id: string, accept: boolean, text?: string]>(),
  /** Stops the Agents that drive the page: their sessions on it end. */
  stop: send<[contents: number]>(),
  /** Stops the Thread that drives the page with Banda's tools, which
   * then waits until `answered`. */
  release: send<[contents: number]>(),
  /** The Person answered what the Thread of `agent` waits for on the
   * page: it may use the page again. False when it waited no more, as
   * after an answer already given. */
  answered: invoke<[contents: number, agent: string], boolean>(),
  /** The Person's answer to whether the Thread of `agent` may use the
   * site it waits for on the page: false when it waited no more. */
  allowed: invoke<
    [contents: number, agent: string, answer: SiteAnswer],
    boolean
  >(),
  /** The turn of the Thread of `agent` ended: it drives no tab now. */
  settled: send<[agent: string]>(),
  /** The Thread of `agent` is gone from the window's lists: its session
   * ended, and the tabs lent to it are the Person's again. */
  ended: send<[agent: string]>(),
  /** Lends the page, a tab of the Person's, to a Thread, by the Person's
   * gesture; or takes it back, with none. Refused for a tab not theirs. */
  lend: invoke<[contents: number, to: Lend | null]>(),
  /** Pins an extension's button to the row, or takes it off, in
   * `browser.toml`. */
  pin: invoke<[extension: string, pinned: boolean]>(),
  /** Removes an extension, once the Person says so. */
  remove: invoke<[extension: string]>(),
  actions: {
    /** Shows the button's popup, `url`, under `under`, the button's place
     * in the window; or closes it when it shows. */
    popup: send<[extension: string, url: string, under: Box]>(),
  },
  /** The keys in force in a page, as the window holds them (ADR 0071,
   * decision 4): main gives the window these, and leaves the mod's keys
   * alone to the page, for the mouse's moves. A Pane says them as it
   * starts, and its window hears this run's downloads in turn. */
  keys: send<[keys: PageKeys]>(),
  /** A key main took from a browser page, by its web contents' ID: the
   * window presses it on the page's element (`pages.ts`), so Banda's
   * actions and the browser's hear it as their own; a key of the mod let
   * go is `up`. */
  key: push<Pressed & { up?: true; page: number }>(),
  /** A wheel event of a sideways swipe a browser page had no use for, by
   * its web contents' ID: the window sends it on the page's slot
   * (`pages.ts`), where the Strip hears it as any swipe over a Pane. */
  swipe: push<Swiped & { page: number }>(),
}

/** The keys in force in a page: the mod, and every key of the window's
 * actions and the browser's. */
export type PageKeys = { mod: Mod; keys: readonly Key[] }

/** The desktop's side of the browser, on `window.banda.browser`. */
export type BrowserHost = HostOf<typeof BROWSER_BRIDGE> & {
  /** The extensions' buttons, which electron-chrome-extensions answers
   * itself (client/desktop/src/preload.ts). */
  actions: {
    state: () => Promise<Actions>
    /** Clicks a button without a popup: the extension hears it. */
    click: (extension: string, tab: number) => Promise<void>
    /** Calls `listener` when any button changes; returns how to stop. */
    listen: (listener: () => void) => () => void
  }
}
