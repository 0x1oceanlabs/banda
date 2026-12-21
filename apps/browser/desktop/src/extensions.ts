/**
 * Chrome's extensions in the browser's profile (ADR 0013, decision 6; ADR
 * 0020). `electron-chrome-extensions` gives them Chrome's APIs, and
 * `electron-chrome-web-store` installs them from the Web Store's own page
 * and keeps them updated. They live in the browser's profile only: an
 * extension that filters requests in the default session breaks the main
 * process's `net.fetch`.
 *
 * The tabs are the Panes' pages: the desktop tells an extension of each
 * as it attaches, and the Pane of the one the Person looks at. A
 * machine's tab is no page here, and no extension hears of it. What an
 * extension asks of the tabs goes to the Panes as `BrowserNews`.
 */
import { type Box, PARTITION } from "@banda/browser-pane/desktop"
import { Context, Effect, FiberSet, Layer, Schema } from "effect"
import {
  app,
  BrowserWindow,
  type ContextMenuParams,
  type MenuItem,
  session,
  type WebContents,
} from "electron"
import { ElectronChromeExtensions } from "electron-chrome-extensions"
import {
  installChromeWebStore,
  uninstallExtension,
} from "electron-chrome-web-store"
import { confirm, Refused, Window } from "@banda/desktop-kit"
import { Popup } from "./popup"
import { pageOf, Tabs, windowOf } from "./tabs"

/** Where a button is in the page, which its popup shows under. */
export const BoxArg = Schema.Struct({
  x: Schema.Finite,
  y: Schema.Finite,
  width: Schema.Finite,
  height: Schema.Finite,
}) satisfies Schema.Decoder<Box>

export class Extensions extends Context.Service<
  Extensions,
  {
    /** A page of the browser attached: extensions see it as a tab. */
    attached(page: WebContents): void
    /** The page the Person looks at, by its ID: the extensions' active
     * tab. Another closes the popup, which spoke of the one before. */
    shown(page: number): Effect.Effect<void>
    /** The name of the extension `id`; refused when there is none. */
    named(id: string): Effect.Effect<string, Refused>
    /** What the extensions add to a page's menu. */
    menuItems(page: WebContents, params: ContextMenuParams): MenuItem[]
    /** Removes the extension `id`, once the Person says so over the
     * window of `from`, Banda's page there; whether it went. */
    remove(id: string, from: WebContents): Effect.Effect<boolean, Refused>
    /** Shows the popup `url` of the extension `id` under `under`, in the
     * window of `from`, Banda's page there, or closes it; a popup is a
     * page of the extension's own. */
    popup(
      id: string,
      url: string,
      under: Box,
      from: WebContents
    ): Effect.Effect<void, Refused>
  }
>()("banda/Extensions") {
  static readonly layer = Layer.effect(Extensions)(
    Effect.gen(function* () {
      const window = yield* Window
      const tabs = yield* Tabs
      // What the library's callbacks run stops with the layer.
      const run = yield* FiberSet.makeRuntimePromise()
      const profile = session.fromPartition(PARTITION)
      const popup = new Popup(profile)
      yield* Effect.addFinalizer(() => Effect.sync(() => popup.close()))
      /** The active tab's web contents. */
      let active = -1
      /** The page the Person looks at in each window, by Banda's page
       * there: the active tab is the one of the window they are in. */
      const looked = new WeakMap<WebContents, number>()
      /** Whether the library is given a page now: it takes each for the
       * active one, which no one asked for. */
      let adding = false
      /** The tab an extension asked for, in the window of the page the
       * Person looks at. An extension sees one window, Banda's. */
      const create = (url?: string) =>
        Effect.gen(function* () {
          const page = yield* tabs.create({ url, by: pageOf(active) })
          const opened = window.now()
          if (!opened)
            return yield* new Refused({ message: "Banda's window is closed." })
          return [page, opened] as [WebContents, BrowserWindow]
        })
      const named = (id: string) =>
        Effect.suspend(() => {
          const found = profile.extensions.getExtension(id)
          return found
            ? Effect.succeed(found.name)
            : Effect.fail(
                new Refused({ message: `There is no extension ${id}.` })
              )
        })

      const extensions = new ElectronChromeExtensions({
        session: profile,
        createTab: (details) => run(create(details.url)),
        createWindow: async (details) => {
          const first = [details.url ?? []].flat()[0]
          const [, opened] = await run(create(first))
          return opened
        },
        // The tab the window said it shows is no news to it: telling it
        // back would show that tab again over what the Person did since,
        // as a tab Ctrl+T opened meanwhile.
        selectTab: (page) => {
          if (!adding && page.id !== active)
            tabs.tell({ kind: "select", from: page.id })
        },
        removeTab: (page) => tabs.tell({ kind: "close", from: page.id }),
      })
      // `chrome.action.openPopup()` opens the library's popup, a window of
      // its own that Hyprland would tile: it closes, and the button's
      // opens in the row instead.
      extensions.on("browser-action-popup-created", (opened) =>
        opened.destroy()
      )
      // The row's buttons show the extensions' icons from crx:// URLs.
      ElectronChromeExtensions.handleCRXProtocol(session.defaultSession)
      void installChromeWebStore({
        session: profile,
        beforeInstall: async ({ localizedName, manifest, browserWindow }) => ({
          action: (await run(
            confirm(browserWindow ?? window.now(), {
              message: `Add “${localizedName}” to Banda's browser?`,
              detail: canDo(manifest),
              yes: "Add extension",
              no: "Cancel",
            })
          ))
            ? "allow"
            : "deny",
        }),
      }).catch((error: unknown) =>
        console.error("banda: the Chrome Web Store did not start:", error)
      )

      const look = (id: number) => {
        const page = pageOf(id)
        if (!page) return
        const its = windowOf(page)
        if (its) looked.set(its, id)
        if (id === active) return
        active = id
        popup.close()
        extensions.selectTab(page)
      }
      // The browser a window shows has the focus there still as the Person
      // comes back to it, and says nothing. A window with no browser has
      // no active tab: one asked for opens in Banda's window.
      const entered = (_: unknown, at: BrowserWindow) => {
        const id = looked.get(at.webContents)
        if (id !== undefined && pageOf(id)) look(id)
        else active = -1
      }
      app.on("browser-window-focus", entered)
      yield* Effect.addFinalizer(() =>
        Effect.sync(() => app.off("browser-window-focus", entered))
      )

      return {
        attached: (page) => {
          const shown = window.now()
          if (!shown) return
          adding = true
          extensions.addTab(page, shown)
          adding = false
          // A tab opened behind stays there: the one the Person looks at
          // is active still (#4887).
          const at = pageOf(active)
          if (at) extensions.selectTab(at)
        },
        shown: (id) => Effect.sync(() => look(id)),
        named,
        menuItems: (page, params) =>
          extensions.getContextMenuItems(page, params),
        remove: (id, from) =>
          Effect.gen(function* () {
            const name = yield* named(id)
            const yes = yield* confirm(BrowserWindow.fromWebContents(from), {
              message: `Remove “${name}” from Banda's browser?`,
              detail: "Its data in the browser goes too.",
              yes: "Remove",
              no: "Cancel",
            })
            if (yes)
              yield* Effect.promise(() =>
                uninstallExtension(id, { session: profile })
              )
            return yes
          }),
        popup: (id, url, under, from) =>
          Effect.gen(function* () {
            yield* named(id)
            if (!url.startsWith(`chrome-extension://${id}/`))
              return yield* new Refused({
                message: `${url} is not a page of the extension ${id}.`,
              })
            const shown = BrowserWindow.fromWebContents(from)
            if (!shown) return
            // Its button's window is the one the Person is in, whether
            // the window said it took the focus or not.
            look(looked.get(from) ?? -1)
            popup.show(shown, id, url, under)
          }),
      }
    })
  )
}

/** What an extension may do, in a line, from its manifest. */
function canDo(manifest: chrome.runtime.Manifest): string {
  const hosts = [
    ...(manifest.host_permissions ?? []),
    ...(manifest.content_scripts ?? []).flatMap((each) => each.matches ?? []),
  ]
  const everywhere = hosts.some((host) =>
    /^(<all_urls>|\*:\/\/\*\/\*|https?:\/\/\*\/\*)$/.test(host)
  )
  const sites = everywhere
    ? "It can read and change what you see on every site."
    : hosts.length
      ? `It can read and change what you see on ${[...new Set(hosts)].length} sites.`
      : "It cannot read the sites you visit."
  const asks = (manifest.permissions ?? []).filter((each) =>
    ["tabs", "cookies", "history", "downloads", "nativeMessaging"].includes(
      each
    )
  )
  return asks.length ? `${sites} It also asks for: ${asks.join(", ")}.` : sites
}
