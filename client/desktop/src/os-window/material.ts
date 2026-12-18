/**
 * The windows' material and frame: what a window that shows Banda's page
 * is made of, and how it follows the look from then on. Where the look
 * asks for the system's glass, the main window lets the system's material
 * through (ADR 0023, ADR 0030); on macOS it draws its own title bar, and
 * the system's window buttons sit in it; and each window paints the
 * look's first colour before its page draws, and hears each look, as it
 * can show it. The bridge's `look` and `frame` are answered here.
 *
 * A part of the device's window (ADR 0089, decision 9): the windows are
 * made through it (`Material.open`), so it is a service. It follows the
 * look in its layer's scope, until main's runtime is disposed.
 */
import {
  BANDA,
  type Look as LookValue,
  type MacMaterial,
} from "@banda/contract/look"
import { type Answers, Look, none, tellPage } from "@banda/desktop-kit"
import { Context, Effect, FiberSet, Layer, Stream } from "effect"
import {
  app,
  BrowserWindow,
  type BrowserWindowConstructorOptions,
  nativeTheme,
} from "electron"
import { BRIDGE } from "../bridge"
import { firstFrame } from "../look"
import { drawn } from "./drawn"

/**
 * How a window lets the system's material through (ADR 0030): vibrancy
 * under the whole window on macOS, acrylic on Windows 11 from 22H2 (build
 * 22621), and on Linux a transparent window for the compositor to blur.
 * Windows 10 has no material: `null`, and the desk is solid there.
 * `made` is what the window is made with; `set` changes it while the
 * window shows, `null` for none, so the glass follows the look, even one
 * that comes after the window opened, as on a Mac's first start. Linux's transparent window
 * is made once: turning it on shows from the next start. `version` is the
 * system's, asked on Windows alone.
 */
export function systemMaterial(
  platform: NodeJS.Platform,
  version: () => string
): {
  made: (kind: MacMaterial) => BrowserWindowConstructorOptions
  set?: (shown: BrowserWindow, kind: MacMaterial | null) => void
  always?: true
} | null {
  return platform === "darwin"
    ? {
        // Bright while the window is not in front too: macOS greys an
        // inactive window's material, and the desk would go dull.
        made: (kind) => ({
          vibrancy: kind as Vibrancy,
          visualEffectState: "active",
        }),
        set: (shown, kind) => shown.setVibrancy(kind as Vibrancy | null),
        // macOS makes a window's compositor see-through only as the
        // window is made: vibrancy set later leaves it opaque, and what
        // scrolls leaves its old frames behind. So the main window is
        // made with it always, and `set` takes it off where the look
        // has no glass.
        always: true,
      }
    : platform !== "win32"
      ? { made: () => ({ transparent: true }) }
      : Number(version().split(".")[2]) >= 22621
        ? {
            made: () => ({ backgroundMaterial: "acrylic" }),
            set: (shown, kind) =>
              shown.setBackgroundMaterial(kind ? "acrylic" : "none"),
          }
        : null
}

/** The material the look asks for: macOS's `mac-material`, which the
 * other systems' one material takes no notice of. */
const kindOf = (now: LookValue | null): MacMaterial =>
  now?.desk.mac_material ?? "sidebar"

type Vibrancy = NonNullable<Parameters<BrowserWindow["setVibrancy"]>[0]>

/** The background of a window that lets the system's material through. */
const CLEAR = "#00000000"

/**
 * On macOS the window draws its own title bar (ADR 0030): the system's is
 * hidden, and its window buttons sit at the start of Banda's bar, in the
 * middle of its height, `INSET` px with the room around them.
 */
const BUTTONS = { x: 12, width: 54, height: 14 }
export const INSET = 2 * BUTTONS.x + BUTTONS.width
/** Banda's bar's height before the first look comes. */
const BAR_HEIGHT = Number.parseFloat(BANDA.light["bar-height"])

/** Where the window buttons sit, for a bar as high as the look says. */
export function buttonsAt(now: LookValue | null): { x: number; y: number } {
  const bar = Number.parseFloat(now?.vars["--bar-height"] ?? "") || BAR_HEIGHT
  return { x: BUTTONS.x, y: Math.round((bar - BUTTONS.height) / 2) }
}

/** The look asks for the system's glass. */
function systemGlass(now: LookValue | null): boolean {
  return now?.desk.glass === true && now.desk.material === "system"
}

export class Material extends Context.Service<
  Material,
  {
    /**
     * Makes a window that shows Banda's page: `make` is handed what the
     * look and the system make it with (its first colour or the system's
     * material, and the main window's frame), and the window it makes
     * follows the look until it is closed. `main` is the main window: the
     * one that lets the system's material through and draws its own title
     * bar; a Pane's own window is solid, in the system's frame.
     */
    readonly open: (
      main: boolean,
      make: (made: BrowserWindowConstructorOptions) => BrowserWindow
    ) => Effect.Effect<BrowserWindow>
    /** The last look as `shown` can show it (`lookIn`); none before the
     * first. */
    readonly lookIn: (
      shown: BrowserWindow | null
    ) => Effect.Effect<LookValue | null>
    /** The room the window buttons take at the bar's start (`frame`):
     * none in full screen, and `null` where the system draws the frame, as
     * it does for a Pane's own window. */
    readonly insetOf: (
      shown: BrowserWindow | null
    ) => Effect.Effect<number | null>
  }
>()("banda/Material") {
  /** The material of the system Electron runs on; a test names another. */
  static readonly layer = (
    platform: NodeJS.Platform = process.platform,
    version: () => string = () => process.getSystemVersion()
  ) =>
    Layer.effect(Material)(
      Effect.gen(function* () {
        const look = yield* Look
        const run = yield* FiberSet.makeRuntime()
        let current: LookValue | null = null
        // A new cover supersedes an earlier frame still waiting to draw.
        let covered: { until: "show" | "resized" | "drawn" } | null = null
        const material = systemMaterial(platform, version)
        const ownFrame = platform === "darwin"
        /** The main window, while it is open. */
        let main: BrowserWindow | null = null
        /** The window that lets the desktop through, if one does (ADR
         * 0023). */
        let clear: BrowserWindow | null = null
        /** The material `clear` shows. */
        let shows: MacMaterial | null = null
        /** The windows that show the page, the main one and each Pane's
         * own. */
        const windows = new Set<BrowserWindow>()

        const insetOf = (shown: BrowserWindow | null): number | null => {
          if (!ownFrame || !shown || shown !== main) return null
          return shown.isFullScreen() ? 0 : INSET
        }

        /** The look as `shown` can show it. The system's glass shows only
         * where the window lets the desktop through, so a solid window's
         * page paints itself; Banda's own glass shows in every window
         * (ADR 0023). */
        const lookIn = (
          shown: BrowserWindow | null,
          now: LookValue
        ): LookValue =>
          systemGlass(now) && (material === null || shown !== clear)
            ? { ...now, desk: { ...now.desk, glass: false } }
            : now

        const listen = (now: LookValue) => {
          current = now
          // Native parts (scrollbars, menus) and the page's own
          // prefers-color-scheme follow the look's mode.
          nativeTheme.themeSource = now.mode
          const background = firstFrame(now, nativeTheme.shouldUseDarkColors)
          // The main window's material follows the look where it can; a
          // Pane's own window is solid.
          const kind = material && systemGlass(now) ? kindOf(now) : null
          const set = material?.set
          if (main && ownFrame) main.setWindowButtonPosition(buttonsAt(now))
          if (main && set && kind !== (main === clear ? shows : null)) {
            clear = kind ? main : null
            shows = kind
            set(main, kind)
            if (kind && !covered) main.setBackgroundColor(CLEAR)
          }
          for (const shown of windows) {
            if (background && (shown !== clear || covered))
              shown.setBackgroundColor(background)
            tellPage(shown.webContents, BRIDGE.look.listen, lookIn(shown, now))
          }
        }
        // Electron's own parts are asked nothing before the app is ready,
        // as when main's root listened from `ready`.
        yield* Effect.forkScoped(
          Effect.promise(() => app.whenReady()).pipe(
            Effect.andThen(
              look.changes.pipe(
                Stream.runForEach((now) => Effect.sync(() => listen(now)))
              )
            )
          )
        )

        return {
          open: (isMain, make) =>
            Effect.map(look.current, (now) => {
              // The system's glass lets its material through (ADR 0023,
              // ADR 0030).
              const glass = isMain && material !== null && systemGlass(now)
              const opened = make({
                ...(isMain &&
                  ownFrame && {
                    titleBarStyle: "hidden",
                    trafficLightPosition: buttonsAt(now),
                  }),
                ...((glass || (isMain && material?.always)) &&
                  material?.made(kindOf(now))),
                backgroundColor: glass
                  ? CLEAR
                  : ((now &&
                      firstFrame(now, nativeTheme.shouldUseDarkColors)) ??
                    (nativeTheme.shouldUseDarkColors ? "#0a0a0a" : "#ffffff")),
              })
              if (isMain && !glass && material?.always)
                material.set?.(opened, null)
              windows.add(opened)
              if (isMain) main = opened
              if (glass) {
                clear = opened
                shows = kindOf(now)
              }
              if (isMain && ownFrame) {
                current = now
                // macOS may show the desktop before its blur is back.
                // Keep vibrancy installed, but paint the look's colour
                // over it while away and through the first frame back.
                const cover = (until: "show" | "resized") => {
                  if (opened !== clear || !current) return
                  const colour = firstFrame(
                    current,
                    nativeTheme.shouldUseDarkColors
                  )
                  if (!colour) return
                  if (!covered) opened.setBackgroundColor(colour)
                  covered = { until }
                }
                const reveal = () => {
                  if (!covered || covered.until === "drawn") return
                  const mine = (covered = { until: "drawn" })
                  run(
                    drawn(opened).pipe(
                      Effect.map(() => {
                        if (covered !== mine) return
                        covered = null
                        if (opened === clear) opened.setBackgroundColor(CLEAR)
                      })
                    )
                  )
                }
                // During full screen changes a hidden window can still
                // report isVisible(). Wait for show even if resized fires.
                opened.on("hide", () => cover("show"))
                opened.on("minimize", () => cover("show"))
                opened.on("show", reveal)
                opened.on("restore", reveal)
                // On macOS "maximize" arrives after the animation.
                // Its first resize has no preceding drag (will-resize).
                let dragging = false
                opened.on("will-resize", () => {
                  dragging = true
                })
                opened.on("resize", () => {
                  if (dragging || (covered && covered.until !== "drawn")) return
                  cover("resized")
                  const mine = covered
                  if (!mine) return
                  // A single, unanimated change of bounds can omit "resized".
                  run(
                    Effect.sleep("1 second").pipe(
                      Effect.map(() => {
                        if (covered === mine) reveal()
                      })
                    )
                  )
                })
                opened.on("resized", () => {
                  dragging = false
                  if (covered?.until === "resized") reveal()
                })
                // In full screen the system hides the window buttons: the
                // bar takes back their room.
                const tellFrame = () =>
                  tellPage(
                    opened.webContents,
                    BRIDGE.frame.listen,
                    insetOf(opened)
                  )
                opened.on("enter-full-screen", tellFrame)
                opened.on("leave-full-screen", tellFrame)
              }
              opened.on("closed", () => {
                windows.delete(opened)
                if (main === opened) {
                  main = null
                  covered = null
                }
                if (clear === opened) clear = null
              })
              return opened
            }),
          lookIn: (shown) =>
            Effect.map(look.current, (now) => (now ? lookIn(shown, now) : now)),
          insetOf: (shown) => Effect.sync(() => insetOf(shown)),
        }
      })
    )
}

/** Main's answers to the page's channels of `look`. */
export const lookAnswers: Answers<typeof BRIDGE.look, Material> = {
  current: [
    none,
    (_, event) =>
      Material.use((material) =>
        material.lookIn(BrowserWindow.fromWebContents(event.sender))
      ),
  ],
}

/** Main's answers to the page's channels of `frame`. */
export const frameAnswers: Answers<typeof BRIDGE.frame, Material> = {
  current: [
    none,
    (_, event) =>
      Material.use((material) =>
        material.insetOf(BrowserWindow.fromWebContents(event.sender))
      ),
  ],
}
