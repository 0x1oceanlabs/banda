/**
 * Whether Banda quits (ADR 0086, decision 3): by Quit Banda, `banda stop`,
 * an update's restart, a quit that went through, or as macOS logs out,
 * restarts or shuts down. It is kept here and nowhere else, with Quit
 * Banda itself, which stops the engine and then quits, and with where
 * Banda's icon is, which a closing window hides by (ADR 0136, decision
 * 2); what closing and quitting do with them are closing.ts's rules. The
 * bridge's `quit` is answered here.
 *
 * A part of the device's window (ADR 0089, decision 9), under the windows
 * (windows.ts), whose main one hides or closes by it. What the app is
 * asked from outside its windows is over them (asked.ts).
 */
import { atWork, quitAsks } from "@banda/contract"
import { type Answer, type Ask, confirm, Engine } from "@banda/desktop-kit"
import { NodeServices } from "@effect/platform-node"
import { Context, Effect, FiberSet, Layer, Schema } from "effect"
import { app, type BrowserWindow, powerMonitor } from "electron"
import type { BRIDGE } from "../bridge"
import { asksOnQuit, type Closing } from "../closing"
import { Stop } from "../engine"
import { hasIcon, recordedTray } from "../tray"
import { hasTrayHost } from "./tray-host"

/** What Quit asks while Agents work, as the contract words it. */
type QuitAsks = NonNullable<ReturnType<typeof quitAsks>>

/** What the app is asked from outside its windows. */
export type AppEvent = "before-quit" | "activate" | "window-all-closed"

/** The app, as this part and asked.ts use it: Electron's in main
 * (`thisApp`), a fake in a test. */
export type App = {
  readonly platform: NodeJS.Platform
  /** Whether Banda's icon is in the menu bar or the tray (`hasIcon`). */
  readonly icon: boolean
  /** Whether a tray host is there to show the icon now (tray-host.ts). */
  readonly trayHost: Effect.Effect<boolean>
  /** Asks the app to quit, as its menu's Quit does: `before-quit` is
   * heard before this returns. */
  readonly quit: () => void
  /** Opens the app again once it has quit (#3591). */
  readonly relaunch: () => void
  /** Calls `heard` on each `event`; returns how to stop. */
  readonly listen: (
    event: AppEvent,
    heard: (event: { preventDefault: () => void }) => void
  ) => () => void
  /** Calls `off` each time the system says it logs out, restarts or
   * shuts down; returns how to stop. */
  readonly onPowerOff: (off: () => void) => () => void
  /** Brings the app to the front, by itself. */
  readonly focus: () => void
  /** Asks the Person `ask` in a system dialog, over `window` when there
   * is one. */
  readonly confirm: (
    window: BrowserWindow | null,
    ask: Ask
  ) => Effect.Effect<boolean>
}

/** The app Electron runs. An AppImage opens again by `startAfter`, which
 * runs a command once this Banda is gone (the updates module's, as main
 * names modules only in modules.ts). */
export const thisApp = (
  startAfter: (command: readonly string[], env: NodeJS.ProcessEnv) => void
): App => ({
  platform: process.platform,
  icon: hasIcon(),
  trayHost: Effect.suspend(() =>
    recordedTray
      ? // Later, as a bus answers: never within the close that asks.
        Effect.as(Effect.yieldNow, recordedTray.host)
      : hasTrayHost({ platform: process.platform }).pipe(
          Effect.provide(NodeServices.layer)
        )
  ),
  quit: () => app.quit(),
  relaunch: () => {
    const image = process.env.APPIMAGE
    if (!image) return app.relaunch()
    // Not `app.relaunch`: its helper runs from this AppImage, unmounted
    // as Banda exits; the image sets its own APPIMAGE and APPDIR again
    // (`startAfterOr`, the updates module's).
    const env = { ...process.env }
    for (const name of ["APPIMAGE", "APPDIR", "ARGV0", "OWD"]) delete env[name]
    startAfter([image, ...process.argv.slice(1)], env)
  },
  listen: (event, heard) => {
    const on = app as unknown as NodeJS.EventEmitter
    on.on(event, heard)
    return () => on.removeListener(event, heard)
  },
  onPowerOff: (off) => {
    powerMonitor.on("shutdown", off)
    return () => powerMonitor.removeListener("shutdown", off)
  },
  focus: () => app.focus({ steal: true }),
  confirm,
})

/** How long a logout, restart or shutdown lets a quit through unasked:
 * macOS's quit comes moments after it says so, and a logout another app
 * stops leaves Quit Banda asking again. */
export const POWERING_OFF = 60_000

export class Quitting extends Context.Service<
  Quitting,
  {
    /** Where the app is, for what closing and quitting do. An update's
     * restart counts as quitting: one that closes the windows before it
     * quits, as `quitAndInstall` does, would otherwise only hide the
     * window on macOS, and never install. */
    readonly closing: () => Closing
    /** Whether it quits now, as the Person or macOS asked. */
    readonly quits: () => boolean
    /** Whether a tray host is there to show Banda's icon now: asked as
     * the window closes on Linux (closing.ts). */
    readonly trayHost: Effect.Effect<boolean>
    /** Whether a quit the app is asked for is Quit Banda, which asks
     * first while Agents work (closing.ts); one that is not goes through,
     * and Banda quits from then on. */
    readonly asksFirst: (hasWindow: boolean) => boolean
    /** The icon's Quit Banda, in the menu bar or the tray: asks the app
     * to quit, as Quit Banda on every system. */
    readonly byIcon: () => void
    /** Quits Banda, asking nothing. */
    readonly leave: () => void
    /**
     * Quit Banda: the engine stops (engine.ts), which stops its Agents,
     * Harnesses and Terminals, and the window quits once it has gone. Its
     * follower hears the engine stop as asked and quits the window too;
     * one that cannot be stopped in time still leaves the window to quit.
     */
    readonly banda: Effect.Effect<void>
    /** Quit Banda, and the app opens again once it has quit (#3591): an
     * engine older than the window is stopped, and the one that starts
     * is the window's own build. Asks `asks` first, where something
     * works; its words where it could not, and on Windows, which
     * cannot stop its engine apart from the window yet. */
    readonly reopen: (asks?: QuitAsks) => Effect.Effect<string | undefined>
    /** An update restarts Banda's app from now: the quit is the
     * update's. */
    readonly updating: () => void
    /** Quit Banda stopped the engine, here or by `banda stop`: the window
     * goes with it, unless an update restarts it. */
    readonly engineStopped: () => void
  }
>()("banda/Quitting") {
  static readonly layer = (app: App) =>
    Layer.effect(Quitting)(
      Effect.gen(function* () {
        const stop = yield* Stop
        const run = yield* FiberSet.makeRuntime()
        /** Set as an update restarts Banda's app. */
        let updating = false
        /** Set once Banda quits: closing the window hides nothing then,
         * and a quit goes through (closing.ts). */
        let quitting = false
        /** Set for a while as macOS logs out, restarts or shuts down. */
        let poweringOff = false
        /** Set while the icon's Quit Banda asks the app to quit. */
        let byIcon = false
        /** Set while Quit and reopen stops the engine: it quits once it
         * knows the engine is gone, and opens Banda again first. */
        let reopening = false

        const closing = (): Closing => ({
          platform: app.platform,
          quitting: quitting || updating,
          poweringOff,
          icon: app.icon,
        })
        const leave = (): void => {
          quitting = true
          app.quit()
        }
        const banda = Effect.sync(() => {
          quitting = true
        }).pipe(
          Effect.andThen(stop.engine),
          Effect.ensuring(Effect.sync(leave))
        )

        // macOS says it logs out, restarts or shuts down before it asks
        // Banda to quit (Electron's `shutdown`, on
        // NSWorkspaceWillPowerOffNotification): that quit goes through
        // unasked, as nobody may be there to answer and macOS would give
        // up waiting; the engine, a launchd job, stops as the session
        // ends. Only there: on Linux the event holds the session's
        // shutdown for Banda (a logind delay lock).
        if (app.platform === "darwin")
          yield* Effect.acquireRelease(
            Effect.sync(() =>
              app.onPowerOff(() => {
                poweringOff = true
                run(
                  Effect.andThen(
                    Effect.sleep(POWERING_OFF),
                    Effect.sync(() => {
                      poweringOff = false
                    })
                  )
                )
              })
            ),
            (stops) => Effect.sync(stops)
          )

        return {
          closing,
          quits: () => quitting || poweringOff,
          trayHost: app.trayHost,
          asksFirst: (hasWindow) => {
            if (asksOnQuit(closing(), hasWindow, byIcon)) return true
            quitting = true
            return false
          },
          byIcon: () => {
            byIcon = true
            try {
              app.quit()
            } finally {
              byIcon = false
            }
          },
          leave,
          banda,
          reopen: (asks) =>
            app.platform === "win32"
              ? // Windows has no `banda stop` yet (ADR 0090, step 10): its
                // engine is the window's child and goes only as it does.
                Effect.succeed(
                  "On Windows Banda cannot do this for you yet: quit Banda, then open it again."
                )
              : (asks
                  ? app.confirm(null, {
                      message: asks.title,
                      detail: asks.detail,
                      yes: asks.quit,
                      no: asks.cancel,
                    })
                  : Effect.succeed(true)
                ).pipe(
                  Effect.flatMap((yes) =>
                    yes
                      ? // Held until Banda is told to open again, so the engine's
                        // stop does not quit it first.
                        Effect.acquireUseRelease(
                          Effect.sync(() => {
                            reopening = true
                          }),
                          () =>
                            Effect.flatMap(stop.stopped, (gone) =>
                              gone
                                ? Effect.try({
                                    try: () => {
                                      app.relaunch()
                                      leave()
                                    },
                                    catch: (error) =>
                                      `Banda could not open again: ${error instanceof Error ? error.message : String(error)}`,
                                  }).pipe(Effect.as(undefined))
                                : Effect.succeed(
                                    "Banda here could not be stopped. Quit Banda, then open it again."
                                  )
                            ),
                          () =>
                            Effect.sync(() => {
                              reopening = false
                            })
                        )
                      : Effect.succeed(undefined)
                  ),
                  Effect.catch((why) => Effect.succeed(why))
                ),
          updating: () => {
            updating = true
          },
          engineStopped: () => {
            if (!updating && !reopening) leave()
          },
        }
      })
    )
}

/** Main's answer to the page's `quit`: Quit Banda (ADR 0086, decision 3).
 * The page asked first when Agents are working. With `reopen` (#3591),
 * main asks, in Quit's words and count, as the engine counts what works,
 * for a page this machine has not let in can count nothing. */
export const quitAnswer: Answer<typeof BRIDGE.quit, Quitting | Engine> = [
  Schema.Tuple([Schema.optionalKey(Schema.Boolean)]),
  ([reopen]) =>
    reopen
      ? Engine.use((engine) => engine.client).pipe(
          Effect.flatMap((client) => Effect.tryPromise(() => atWork(client))),
          // As Quit: an engine that does not say in time counts as an
          // Agent at work, so it asks (atWork's UNSAID).
          Effect.map((at) => quitAsks(at, process.platform === "darwin")),
          Effect.orElseSucceed(() => undefined),
          Effect.flatMap((asks) =>
            Quitting.use((quitting) => quitting.reopen(asks ?? undefined))
          )
        )
      : Quitting.use((quitting) => quitting.banda).pipe(Effect.as(undefined)),
]
