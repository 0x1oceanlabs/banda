/**
 * Banda's windows: the main one, and each window that shows Banda's page,
 * as a Pane's own does (ADR 0025, decision 9). Which window the main one
 * is, how it opens, and how it comes to the front are kept here and
 * nowhere else; the kit's `Window`, which a module asks which window it
 * is, is answered from here.
 *
 * The main window hides as it closes where Banda lives in the menu bar
 * or the tray, unless Banda quits (closing.ts; ADR 0086, decision 4; ADR
 * 0136, decision 2), by whether Banda quits and where its icon is
 * (quitting.ts): on Linux it asks first whether a tray host is there,
 * and closes where none is known; on macOS it leaves full screen first;
 * on Windows the first hide says that Banda still runs (still-runs.ts).
 * The Dock's icon follows the windows there are (dock.ts). Main's root hands in how the Panes' own windows close,
 * which are kept over the windows (popped.ts).
 *
 * A part of the device's window (ADR 0089, decision 9), made of what the
 * look says (material.ts).
 */
import { join } from "node:path"
import { Window } from "@banda/desktop-kit"
import { Context, Effect, FiberSet, Layer } from "effect"
import {
  app,
  BrowserWindow,
  type BrowserWindowConstructorOptions,
  shell,
  type WebContents,
} from "electron"
import { channel, titled } from "../channel"
import { hidesOnClose, onClose } from "../closing"
import { revive } from "../revive"
import { Dock } from "./dock"
import { Material } from "./material"
import { PAGE } from "./page"
import { Quitting } from "./quitting"
import { sayStillRuns } from "./still-runs"

/** What the page answers once it has drawn the frame it is at; a page
 * that draws none answers all the same, a while later. */
const DRAWN =
  "new Promise((drawn) => { requestAnimationFrame(() => setTimeout(drawn)); setTimeout(drawn, 1000) })"

/** How long a closing window waits for that, at most: a page that does
 * not draw, as one busy or out of sight, is hidden all the same. */
export const DRAWS = "250 millis"

/** What the windows ask of main's root, which keeps it. */
export type Root = {
  /** The modules' parts hear of each window that shows the page. */
  readonly opened: (contents: WebContents) => void
  /** Closes the Panes' own windows, back to their places: they are the
   * main window's, and go as it hides or closes. */
  readonly closePopped: () => void
}

/** What a window that shows the page is made with, but for what the look
 * and the page decide, and its title, which is the app's name. */
export type PageOptions = Omit<
  BrowserWindowConstructorOptions,
  "show" | "backgroundColor" | "webPreferences" | "title"
>

export class Windows extends Context.Service<
  Windows,
  {
    /** The main window now; none while it is closed. */
    readonly main: () => BrowserWindow | null
    /** Whether the main window was ever opened: before that, main's root
     * opens the first. */
    readonly began: () => boolean
    /** Whether the main window shows: not once it was closed to hide,
     * while it waits to. */
    readonly shown: () => boolean
    /** The main window, or `shown`, brought to the front; none when it is
     * closed. On macOS, from the menu bar alone, the Dock's icon comes
     * back first, and Banda comes to the front. */
    readonly inFront: (shown?: BrowserWindow | null) => BrowserWindow | null
    /** Opens the main window; one the engine opened Banda for loads its
     * page, and shows only when asked (`shows`). */
    readonly open: (shows?: boolean) => Effect.Effect<BrowserWindow>
    /** The main window brought to the front, or opened where there is
     * none. */
    readonly openBanda: Effect.Effect<BrowserWindow>
    /** A window that shows Banda's page, solid, in the system's frame, as
     * it is ready: a Pane's own. */
    readonly page: (options: PageOptions) => Effect.Effect<BrowserWindow>
  }
>()("banda/Windows") {
  /** The windows, and the kit's `Window` answered from them. */
  static readonly layer = (root: Root) =>
    Layer.effect(Window)(
      Windows.use((windows) => Effect.succeed({ now: windows.main }))
    ).pipe(Layer.provideMerge(Layer.effect(Windows)(make(root))))
}

const make = (root: Root) =>
  Effect.gen(function* () {
    const material = yield* Material
    const quitting = yield* Quitting
    const dock = yield* Dock
    const { platform } = quitting.closing()
    const run = yield* FiberSet.makeRuntime()
    let window: BrowserWindow | null = null
    let began = false
    /** The close the window waits on to hide, by its number, while it
     * waits: for its page's frame, or on macOS to leave full screen. Shown
     * again meanwhile, it stays shown, and a later close takes its place;
     * 0 while none waits. */
    let hiding = 0
    let closed = 0

    const inFront = (shown = window): BrowserWindow | null => {
      if (!shown) return null
      if (shown === window) hiding = 0
      void dock.show()?.then(() => app.focus({ steal: true }))
      if (shown.isMinimized()) shown.restore()
      shown.show()
      shown.focus()
      return shown
    }

    /** A window that shows Banda's page, made of what the look says
     * (`main` for the main window; material.ts), as it is ready, unless it
     * `shows` only when asked. */
    const pageWindow = (options: PageOptions, main = false, shows = true) =>
      Effect.map(
        material.open(
          main,
          (made) =>
            new BrowserWindow({
              ...options,
              title: channel.name,
              show: false,
              ...made,
              webPreferences: {
                preload: join(import.meta.dirname, "preload.cjs"),
                sandbox: true,
                contextIsolation: true,
                nodeIntegration: false,
                // Banda's sounds play before the Person first clicks (ADR
                // 0009).
                autoplayPolicy: "no-user-gesture-required",
                // The browser's pages (@banda/browser-desktop).
                webviewTag: true,
              },
            })
        ),
        (opened) => {
          root.opened(opened.webContents)
          if (shows) opened.once("ready-to-show", () => opened.show())
          // The Dock's icon is there while a window is open, however it
          // shows.
          opened.on("show", dock.follow)
          opened.on("hide", dock.follow)
          opened.on("minimize", dock.follow)
          opened.on("closed", dock.follow)
          opened.on("focus", () => opened.flashFrame(false))
          // The page signs its titles "Banda"; the window's say which
          // Banda it is. A title Chromium made up of an address is not
          // the page's.
          opened.on("page-title-updated", (event, title, explicit) => {
            event.preventDefault()
            opened.setTitle(titled(explicit ? title : ""))
          })
          const contents = opened.webContents
          // A page whose process died loads again, as it was (#343).
          revive(contents)
          // The page never leaves: links open in the browser, nothing
          // navigates.
          contents.setWindowOpenHandler(({ url }) => {
            if (/^https?:\/\//.test(url)) void shell.openExternal(url)
            return { action: "deny" }
          })
          contents.on("will-navigate", (event) => {
            event.preventDefault()
            if (/^https?:\/\//.test(event.url))
              void shell.openExternal(event.url)
          })
          if (!app.isPackaged) {
            contents.on("before-input-event", (event, input) => {
              if (input.type === "keyDown" && input.key === "F12") {
                contents.toggleDevTools()
                event.preventDefault()
              }
            })
          }
          return opened
        }
      )

    const open = (shows = true) =>
      Effect.map(
        pageWindow(
          {
            width: 1280,
            height: 820,
            minWidth: 640,
            minHeight: 420,
          },
          true,
          shows
        ),
        (opened) => {
          void opened.loadURL(PAGE)
          /** Hides it, where Banda lives in the menu bar or the tray.
           * Its Panes in windows of their own close, back to their
           * places, as they do when it closes. It hides once its page
           * has drawn the frame it is at, or did not say so in time:
           * hidden in the middle of one, the page may wait for it for
           * good (#3983). Shown again meanwhile, it stays shown. */
          const hide = () => {
            root.closePopped()
            const mine = (hiding = ++closed)
            const waits = () => hiding === mine && !opened.isDestroyed()
            const drawn = () =>
              run(
                Effect.tryPromise(() =>
                  opened.webContents.executeJavaScript(DRAWN)
                ).pipe(
                  Effect.ignore,
                  Effect.timeoutOption(DRAWS),
                  Effect.andThen(
                    Effect.sync(() => {
                      if (!waits()) return
                      hiding = 0
                      opened.hide()
                      sayStillRuns(platform, () => void inFront())
                    })
                  )
                )
              )
            if (platform !== "darwin" || !opened.isFullScreen()) return drawn()
            // On macOS a window hidden in full screen would leave its
            // Space black: it leaves full screen first, and comes back
            // windowed.
            opened.once("leave-full-screen", () => {
              if (waits()) drawn()
            })
            opened.setFullScreen(false)
          }
          /** Set while a tray host is asked for, and once none was
           * known: the close that follows goes through. */
          let asking = false
          let closes = false
          // It hides as it closes, unless Banda quits, where its icon
          // is and, on Linux, a tray host to show it (closing.ts).
          opened.on("close", (event) => {
            if (closes) return
            const does = onClose(quitting.closing())
            if (does === "close") return
            event.preventDefault()
            if (does === "hide") return hide()
            if (asking) return
            asking = true
            run(
              Effect.map(quitting.trayHost, (host) => {
                asking = false
                if (opened.isDestroyed()) return
                if (hidesOnClose(quitting.closing(), host)) return hide()
                closes = true
                opened.close()
              })
            )
          })
          opened.on("closed", () => {
            window = null
            // Their Panes are the window's: they go with it.
            root.closePopped()
          })
          window = opened
          began = true
          return opened
        }
      )

    return {
      main: () => window,
      began: () => began,
      shown: () => hiding === 0 && !!window?.isVisible(),
      inFront,
      open,
      openBanda: Effect.suspend(() => {
        const shown = inFront()
        return shown ? Effect.succeed(shown) : open()
      }),
      page: (options: PageOptions) => pageWindow(options),
    }
  })
