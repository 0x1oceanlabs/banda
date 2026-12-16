/** Helpers for main's unit tests (`*.test.ts`). */
import { mkdtempSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type { Engine as Client, Refusal, Status } from "@banda/contract"
import type { Look } from "@banda/contract/look"
import { Engine } from "@banda/desktop-kit"
import { vi } from "@effect/vitest"
import { Effect, Layer } from "effect"

/** A shell script in a folder of its own; returns its path. */
export function script(text: string): string {
  const program = join(mkdtempSync(join(tmpdir(), "banda-test-")), "program")
  writeFileSync(program, `#!/bin/sh\n${text}\n`, { mode: 0o755 })
  return program
}

/** The app as os-window/quitting.ts and asked.ts use it (`App`), faked:
 * what it `did`, in order, who listens to it, and what it is asked from
 * outside. A system dialog is answered `yes`. Its icon is in the menu bar
 * or the tray unless `icon` says otherwise, and a tray `host` is there.
 * Asked to quit, it asks its listeners first, as Electron does, and
 * quits unless one stops it. */
export function fakeApp(
  platform: NodeJS.Platform,
  yes = false,
  { icon = true, host = true } = {}
) {
  type Heard = (event: { preventDefault: () => void }) => void
  const did: string[] = []
  const listeners = new Map<string, Set<Heard>>()
  const power = new Set<() => void>()
  /** The app is asked `event`; whether a listener stopped it. */
  const asked = (event: string) => {
    let stopped = false
    for (const heard of listeners.get(event) ?? [])
      heard({ preventDefault: () => (stopped = true) })
    return stopped
  }
  return {
    did,
    app: {
      platform,
      icon,
      trayHost: Effect.succeed(host),
      quit: () => {
        if (!asked("before-quit")) did.push("quit")
      },
      relaunch: () => void did.push("relaunch"),
      listen: (event: string, heard: Heard) => {
        const all = listeners.get(event) ?? new Set()
        listeners.set(event, all.add(heard))
        return () => void all.delete(heard)
      },
      onPowerOff: (off: () => void) => {
        power.add(off)
        return () => void power.delete(off)
      },
      focus: () => void did.push("focus"),
      confirm: (over: unknown, ask: { message: string }) =>
        Effect.sync(() => {
          did.push(`${over ? "over the window" : "alone"}: ${ask.message}`)
          return yes
        }),
    },
    /** How many listen to the app, its power included. */
    listening: () =>
      power.size + [...listeners.values()].reduce((n, all) => n + all.size, 0),
    asked,
    /** The system says it logs out, restarts or shuts down. */
    powerOff: () => {
      for (const off of power) off()
    },
  }
}

/** This machine's engine as the look follows it (look.ts), faked: main's
 * client of an engine that answers `look.read` with what `read` says,
 * and says its look's `rev` to whoever hears `look.changed`, as it is
 * first and each time it is `said`. It is away until it is `open`. */
export function fakeLookEngine(read: () => Promise<Look>) {
  let status: Status = { state: "connecting" }
  let rev: string | undefined
  /** Whether it has a `look.changed` to hear. */
  let serves = true
  const watchers = new Set<(status: Status) => void>()
  type Hearing = {
    piece: (changed: { rev: string }) => void
    end: (refusal?: Refusal) => void
  }
  const hearing = new Set<Hearing>()
  const client = {
    watch: (watcher: (status: Status) => void) => {
      watchers.add(watcher)
      watcher(status)
      return () => void watchers.delete(watcher)
    },
    stream: (
      _: undefined,
      method: string,
      __: object,
      piece: Hearing["piece"],
      end: Hearing["end"]
    ) => {
      if (method !== "look.changed") throw new Error(method)
      const one = { piece, end }
      hearing.add(one)
      if (!serves) fake.end({ code: "not_found", message: "No look.changed." })
      else if (rev !== undefined) piece({ rev })
      return () => void hearing.delete(one)
    },
    call: (method: string) =>
      method === "look.read" ? read() : Promise.reject(new Error(method)),
  }
  const fake = {
    layer: Layer.succeed(Engine)({
      address: Effect.die("unused"),
      client: Effect.succeed(client as unknown as Client),
      door: Effect.die("unused"),
    }),
    /** Main's client opens on the engine's boot `boot`. */
    open: (boot: string) => {
      status = { state: "open", engine: "banda test", modules: ["look"], boot }
      for (const watcher of watchers) watcher(status)
    },
    /** The engine says its look is `now`. */
    say: (now: string) => {
      rev = now
      for (const one of hearing) one.piece({ rev: now })
    },
    /** The engine ends the stream for all who hear it. */
    end: (refusal?: Refusal) => {
      for (const one of [...hearing]) {
        hearing.delete(one)
        one.end(refusal)
      }
    },
    /** Whether it has a `look.changed`: an engine from before it served
     * a look has none, and refuses whoever asks. */
    serves: (now: boolean) => void (serves = now),
    /** How many hear its `look.changed`. */
    hearing: () => hearing.size,
  }
  return fake
}

/** Waits until `check` passes, so a busy machine only takes longer: for
 * what is to come, and never for what is not. */
export const soon = (check: () => void) =>
  Effect.promise(() => vi.waitFor(check, { timeout: 4000, interval: 5 }))
