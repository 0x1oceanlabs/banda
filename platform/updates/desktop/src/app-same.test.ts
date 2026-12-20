/**
 * One machine on every system (app.ts): the same looks and the same
 * Update give the same steps on Linux, macOS and Windows, whatever
 * installs (installer.ts).
 */
import { EventEmitter } from "node:events"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type { UpdateState } from "@banda/contract/updates"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

const updater = vi.hoisted(() => ({
  checkForUpdates: vi.fn(async () => null),
  downloadUpdate: vi.fn(async () => []),
  setFeedURL: vi.fn(),
  quitAndInstall: vi.fn(),
  autoInstallOnAppQuit: false,
  autoRunAppAfterInstall: true,
}))
const electron = vi.hoisted(() => ({
  isPackaged: true,
  getVersion: () => "0.1.0-dev.826",
  getPath: (): string => "/nowhere",
  getAppPath: (): string => "/nowhere",
  quit: vi.fn(),
  on() {},
}))
vi.mock("electron-updater", () => ({
  autoUpdater: updater,
  Provider: class {},
}))
/** Squirrel.Mac, as Electron gives it: it takes the version and says so,
 * or refuses it as a test says. */
const squirrel = vi.hoisted(() => ({
  refuses: undefined as Error | undefined,
  listeners: new Map<string, (...args: unknown[]) => void>(),
  once(event: string, listener: (...args: unknown[]) => void) {
    squirrel.listeners.set(event, listener)
  },
  off(event: string) {
    squirrel.listeners.delete(event)
  },
  checkForUpdates: vi.fn(() => {
    const [event, arg] = squirrel.refuses
      ? ["error", squirrel.refuses]
      : ["update-downloaded", undefined]
    queueMicrotask(() => squirrel.listeners.get(event)?.(arg))
  }),
}))
vi.mock("electron", () => ({ app: electron, autoUpdater: squirrel }))
const spawned = vi.hoisted(() =>
  vi.fn<(command: string, args: string[]) => { unref(): void }>(() => ({
    unref() {},
  }))
)
vi.mock("node:child_process", () => ({ spawn: spawned }))
const cask = vi.hoisted(() => ({ brew: undefined as Brew | undefined }))
vi.mock("./brew", async (original) => ({
  ...(await original<typeof import("./brew")>()),
  brewOf: () => cask.brew,
}))

import { type App, appOf, updates } from "./app"
import { AFTER_SWAP } from "./installer"
import type { Brew } from "./brew"

const NEW = "0.1.0-dev.827"
const looked = (): UpdateState => ({
  running: "0.1.0-dev.826",
  newest: NEW,
  looked: Date.now(),
})
const platform = process.platform
const execPath = process.execPath
let events: EventEmitter
let folder: string
let alone = false

beforeEach(() => {
  vi.useFakeTimers()
  vi.spyOn(console, "warn").mockImplementation(() => {})
  events = new EventEmitter()
  Object.assign(updater, { on: events.on.bind(events) })
  updater.quitAndInstall.mockClear()
  updater.downloadUpdate.mockClear()
  squirrel.checkForUpdates.mockClear()
  squirrel.refuses = undefined
  spawned.mockClear()
  electron.quit.mockClear()
  folder = mkdtempSync(join(tmpdir(), "banda-same-update-"))
  electron.getPath = () => folder
  alone = false
})
afterEach(() => {
  rmSync(folder, { recursive: true, force: true })
  Object.defineProperty(process, "platform", { value: platform })
  Object.defineProperty(process, "execPath", { value: execPath })
  vi.unstubAllEnvs()
  vi.clearAllTimers()
  vi.useRealTimers()
  vi.restoreAllMocks()
})

/** macOS's app signed ad hoc, which brew updates (ADR 0121), and one
 * packed with the Developer ID, which swaps itself (ADR 0205). */
type System = "Linux" | "macOS" | "macOS signed" | "Windows"

/** Banda Dev on `system`, and whether it restarted into the new version. */
function on(system: System) {
  const image = join(folder, "banda-dev-0.1.0-dev.826-x86_64.AppImage")
  writeFileSync(image, "")
  vi.stubEnv("APPIMAGE", system === "Linux" ? image : "")
  vi.stubEnv("BANDA_UPDATES", "")
  const mac = system.startsWith("macOS")
  Object.defineProperty(process, "platform", {
    value: system === "Linux" ? "linux" : mac ? "darwin" : "win32",
  })
  // Where electron-builder put the app, and what it wrote of its signing.
  const app = join(folder, "Banda Dev.app")
  Object.defineProperty(process, "execPath", {
    value: mac ? join(app, "Contents/MacOS/banda-dev") : execPath,
  })
  const packed = join(app, "Contents/Resources/app.asar")
  mkdirSync(packed, { recursive: true })
  const signed = system === "macOS signed" ? { signed: "developer-id" } : {}
  writeFileSync(join(packed, "package.json"), JSON.stringify(signed))
  electron.getAppPath = () => packed
  const brew = {
    newest: vi.fn(async () => NEW),
    fetch: vi.fn(async () => {}),
    upgrade: vi.fn(async () => true),
    reopen: vi.fn(),
  }
  // brew installed both of a Mac's; the signed one takes no brew.
  cask.brew = mac ? brew : undefined
  const mine: App = {
    name: "Banda Dev",
    folder: "banda-dev",
    which: "dev",
    repository: { owner: "o", repo: "r" },
    listApp: () => {},
    listedImage: () => undefined,
    alone: () => alone,
    quits: () => false,
  }
  const told: string[] = []
  const update = updates(mine, {
    check: async () => looked(),
    app: async (said) => told.push(said.phase),
  })
  return {
    update,
    /** Each thing it told the engine, in a word. */
    said: () => told,
    /** The engine looked, and the release offers the new version. */
    async offered() {
      update.heard(looked())
      events.emit("update-available", { version: NEW })
      // electron-updater's download ends, with the file it took; brew's
      // needs no word.
      const downloadedFile = join(folder, "cache", "banda-dev-new.AppImage")
      mkdirSync(join(folder, "cache"), { recursive: true })
      writeFileSync(downloadedFile, "")
      events.emit("update-downloaded", { version: NEW, downloadedFile })
      await vi.advanceTimersByTimeAsync(0)
    },
    // electron-updater's installers quit Banda; the others quit by
    // themselves.
    restarted: () =>
      system === "Windows" || system === "macOS signed"
        ? updater.quitAndInstall.mock.calls.length > 0
        : electron.quit.mock.calls.length > 0,
    brew,
  }
}

const SYSTEMS: System[] = ["Linux", "macOS", "macOS signed", "Windows"]

it.each(SYSTEMS)(
  "on %s, Update says Installing, then Restarting, and restarts",
  async (system) => {
    const banda = on(system)
    await banda.offered()
    expect(banda.update.current()).toMatchObject({ state: "ready" })
    // The engine asks, as the Person said Update.
    banda.update.heard({
      ...looked(),
      app: appOf(banda.update.current()),
      wants_app: Date.now() + 60_000,
    })
    await vi.advanceTimersByTimeAsync(1000)
    // A download shows only where the installer says how far it is.
    expect(banda.said().filter((word) => word !== "downloading")).toEqual([
      "none",
      "ready",
      "installing",
      "restarting",
    ])
    expect(banda.restarted()).toBe(true)
  }
)

it.each(SYSTEMS)(
  "on %s, with no window shown, it restarts by itself only where Banda can stay with none",
  async (system) => {
    const banda = on(system)
    await banda.offered()
    // Shown, it waits for the Person.
    await vi.advanceTimersByTimeAsync(10 * 60_000)
    expect(banda.restarted()).toBe(false)
    alone = true
    await vi.advanceTimersByTimeAsync(61_000)
    // A Mac's lives in the menu bar; the others have no tray yet (#1870).
    expect(banda.restarted()).toBe(system.startsWith("macOS"))
    expect(banda.said().filter((word) => word !== "downloading")).toEqual([
      "none",
      "ready",
    ])
  }
)

it("a Mac packed with the Developer ID swaps itself, asks nothing of brew, and opens again once swapped, as it was (ADR 0205)", async () => {
  const banda = on("macOS signed")
  await banda.offered()
  expect(updater.downloadUpdate).toHaveBeenCalled()
  // Squirrel takes nothing until a restart installs: a quit before it
  // swaps nothing.
  expect(updater.autoInstallOnAppQuit).toBe(false)
  expect(updater.autoRunAppAfterInstall).toBe(false)
  expect(squirrel.checkForUpdates).not.toHaveBeenCalled()
  alone = true
  await vi.advanceTimersByTimeAsync(61_000)
  expect(squirrel.checkForUpdates).toHaveBeenCalledTimes(1)
  expect(updater.quitAndInstall).toHaveBeenCalled()
  expect(banda.brew.newest).not.toHaveBeenCalled()
  expect(banda.brew.upgrade).not.toHaveBeenCalled()
  // What opens it again waits for Squirrel's swap to the new version,
  // then opens the app with no window, as it had none.
  const [, args] = spawned.mock.calls.at(-1)!
  expect(args).toEqual([
    "-c",
    expect.stringContaining('exec "$@"'),
    String(process.pid),
    "/bin/bash",
    "-c",
    AFTER_SWAP,
    "_",
    join(folder, "Banda Dev.app"),
    NEW,
    "/usr/bin/open",
    "-g",
    "-j",
    join(folder, "Banda Dev.app"),
    "--args",
    "--hidden",
  ])
})

it("a version Squirrel refuses is not installed, and Banda neither quits nor opens again", async () => {
  const banda = on("macOS signed")
  await banda.offered()
  squirrel.refuses = new Error("Code signature did not match")
  alone = true
  await vi.advanceTimersByTimeAsync(61_000)
  expect(squirrel.checkForUpdates).toHaveBeenCalled()
  expect(updater.quitAndInstall).not.toHaveBeenCalled()
  expect(spawned).not.toHaveBeenCalled()
  expect(banda.update.current()).toMatchObject({ state: "failed" })
})
