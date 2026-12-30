import { EventEmitter } from "node:events"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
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
  on: (() => {}) as (event: string, listener: () => void) => void,
}))
const electron = vi.hoisted(() => ({
  isPackaged: true,
  getVersion: () => "0.1.0-dev.420",
  getPath: (): string => "/nowhere",
  on: (() => {}) as (event: string, listener: () => void) => void,
}))
vi.mock("electron-updater", () => ({
  autoUpdater: updater,
  Provider: class {},
}))
vi.mock("electron", () => ({ app: electron }))
/** The AppImage's installer, in place of the real one (appimage.test.ts
 * holds that): the file it would swap is none of the machine's. It hears
 * electron-updater as the real one does. */
const installer = vi.hoisted(() => ({
  relaunch: vi.fn(),
  cannot: (): string | undefined => undefined,
  /** What the last quit was told: whether it installs. */
  quit: undefined as boolean | undefined,
}))
vi.mock("./appimage", () => ({
  appImageInstaller: () => {
    let taking: { done: (down: boolean) => void } | undefined
    updater.on("update-downloaded", () => taking?.done(true))
    return {
      name: "Banda",
      downloads: true,
      unseen: false,
      cannot: () => installer.cannot(),
      take: (_info: unknown, on: { done: (down: boolean) => void }) => {
        taking = on
        void updater.downloadUpdate()
      },
      install: async () => true,
      relaunch: installer.relaunch,
      quitting: (installs: boolean) => {
        installer.quit = installs
      },
    }
  },
}))
// A restart starts the new AppImage after this one: not in a test.
vi.mock("node:child_process", () => ({
  spawn: () => ({ unref() {} }),
}))

import { type App, type Engine, type Updates, updates } from "./app"

const HOUR = 3_600_000
let events: EventEmitter
let quits: EventEmitter
let folder: string
let listed: string | undefined
let mine: App
/** What the engine answers `updates.check` with, as it looks. */
let engine: Engine & {
  check: ReturnType<typeof vi.fn>
  app: ReturnType<typeof vi.fn>
}
/** The engine asks the app to restart, as the Person said Update: each
 * time until a time of its own, as the engine's are. */
let asks = 0
const want = (update: Updates) =>
  update.heard({
    running: "0.1.0-dev.420",
    newest: "0.1.0-dev.421",
    wants_app: Date.now() + 60_000 + asks++,
  })

/** What the engine says once it looked, at `at`, and found `newest`. */
const looked = (newest = "0.1.0-dev.421", at = Date.now()): UpdateState => ({
  running: "0.1.0-dev.420",
  newest,
  looked: at,
})

beforeEach(() => {
  installer.quit = undefined
  installer.cannot = () => undefined
  vi.useFakeTimers()
  vi.spyOn(console, "warn").mockImplementation(() => {})
  events = new EventEmitter()
  quits = new EventEmitter()
  Object.assign(updater, { on: events.on.bind(events) })
  electron.on = quits.on.bind(quits)
  for (const fn of [
    updater.checkForUpdates,
    updater.downloadUpdate,
    updater.setFeedURL,
    updater.quitAndInstall,
    installer.relaunch,
  ])
    fn.mockClear()
  folder = mkdtempSync(join(tmpdir(), "banda-update-"))
  const image = join(folder, "banda-dev-0.1.0-dev.420-x86_64.AppImage")
  writeFileSync(image, "")
  electron.getPath = () => folder
  listed = image
  mine = {
    name: "Banda Dev",
    folder: "banda-dev",
    which: "dev",
    repository: { owner: "o", repo: "r" },
    listApp: () => {},
    listedImage: () => listed,
    alone: () => false,
    quits: () => false,
  }
  engine = {
    check: vi.fn(async () => looked()),
    app: vi.fn(async () => ({})),
  }
  vi.stubEnv("APPIMAGE", image)
  vi.stubEnv("BANDA_UPDATES", "")
})
afterEach(() => {
  vi.clearAllTimers()
  vi.useRealTimers()
  vi.restoreAllMocks()
  vi.unstubAllEnvs()
  rmSync(folder, { recursive: true, force: true })
})

/** A version's update, as the source answers it. */
const offer = (version: string) => ({
  version,
  releaseNotes: [{ version, note: `the change in ${version}` }],
})

/** Banda Dev with 0.1.0-dev.421 down and ready, once its engine looked. */
function ready(leaving = vi.fn()) {
  const update = updates(mine, engine, leaving)
  update.heard(looked())
  events.emit("update-available", offer("0.1.0-dev.421"))
  events.emit("update-downloaded", offer("0.1.0-dev.421"))
  expect(update.current()).toMatchObject({
    state: "ready",
    version: "0.1.0-dev.421",
  })
  return update
}

/** Whether the quit now would install the version ready, as its
 * installer is told. */
function quitInstalls(): boolean {
  quits.emit("will-quit")
  return process.platform === "win32"
    ? updater.autoInstallOnAppQuit
    : installer.quit === true
}

/** The machine sleeps for `ms`: the clock moves on, the timers do not. */
function sleep(ms: number) {
  vi.setSystemTime(Date.now() + ms)
}

/** Whether Banda restarted into the version ready, a moment after it
 * said so. */
async function restarted(): Promise<boolean> {
  await vi.advanceTimersByTimeAsync(200)
  return (
    installer.relaunch.mock.calls.length +
      updater.quitAndInstall.mock.calls.length >
    0
  )
}

it("reads the release its engine found newest, once for each look the engine made", () => {
  const update = updates(mine, engine)
  const [source] = updater.setFeedURL.mock.calls[0] as [
    { provider: string; which: string; folder: string; newest: () => unknown },
  ]
  expect(source).toMatchObject({
    provider: "custom",
    which: "dev",
    folder: "banda-dev",
  })
  expect(update.current()).toMatchObject({ state: "none", always: true })
  // It looks at nothing by itself: the engine looks.
  vi.advanceTimersByTime(2 * HOUR)
  expect(updater.checkForUpdates).not.toHaveBeenCalled()
  const first = looked("0.1.0-dev.421", 1000)
  update.heard(first)
  expect(source.newest()).toBe("0.1.0-dev.421")
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(1)
  // A take's progress is no new look.
  update.heard({
    ...first,
    taking: { version: "0.1.0-dev.421", share: 0.5, size: 1 },
  })
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(1)
  update.heard(looked("0.1.0-dev.422", 2000))
  expect(source.newest()).toBe("0.1.0-dev.422")
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(2)
  expect(engine.check).not.toHaveBeenCalled()
})

it("downloads what a look offers, and installs it at the quit", () => {
  ready()
  expect(updater.downloadUpdate).toHaveBeenCalledTimes(1)
  expect(quitInstalls()).toBe(true)
})

it("keeps reading while a version is ready, and keeps it while it is offered", () => {
  const update = ready()
  vi.advanceTimersByTime(HOUR)
  update.heard(looked())
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(2)
  events.emit("update-available", offer("0.1.0-dev.421"))
  expect(update.current()).toMatchObject({ state: "ready" })
  // It is down: no download again.
  expect(updater.downloadUpdate).toHaveBeenCalledTimes(1)
  expect(quitInstalls()).toBe(true)
})

it("downloads a newer version in place of the one ready", () => {
  const update = ready()
  vi.advanceTimersByTime(HOUR)
  update.heard(looked("0.1.0-dev.425"))
  events.emit("update-available", offer("0.1.0-dev.425"))
  expect(update.current()).toMatchObject({
    state: "downloading",
    version: "0.1.0-dev.425",
  })
  expect(updater.downloadUpdate).toHaveBeenCalledTimes(2)
  // Not while it downloads: the one ready went with its download.
  expect(quitInstalls()).toBe(false)
  events.emit("update-downloaded", offer("0.1.0-dev.425"))
  expect(update.current()).toMatchObject({
    state: "ready",
    version: "0.1.0-dev.425",
  })
  expect(quitInstalls()).toBe(true)
})

it("drops a version ready once a look finds it withdrawn (ADR 0092, decision 10)", () => {
  const update = ready()
  vi.advanceTimersByTime(HOUR)
  update.heard(looked("0.1.0-dev.420"))
  events.emit("update-not-available", { version: "0.1.0-dev.420" })
  expect(update.current()).toMatchObject({ state: "none" })
  expect(quitInstalls()).toBe(false)
  // Restart has nothing to install.
  want(update)
  expect(updater.quitAndInstall).not.toHaveBeenCalled()
})

it("installs nothing at the quit once the last look is over an hour old", () => {
  const update = ready()
  // Two hours with no answer: offline, or asleep.
  vi.advanceTimersByTime(2 * HOUR)
  expect(quitInstalls()).toBe(false)
  update.heard(looked())
  events.emit("update-available", offer("0.1.0-dev.421"))
  expect(quitInstalls()).toBe(true)
})

it("restarts at once into a version the last look offered, and stops no engine", async () => {
  const leaving = vi.fn()
  const update = ready(leaving)
  want(update)
  expect(update.current()).toMatchObject({ doing: "installing" })
  await vi.advanceTimersByTimeAsync(0)
  expect(update.current()).toMatchObject({ doing: "restarting" })
  expect(await restarted()).toBe(true)
  expect(leaving).toHaveBeenCalledTimes(1)
  expect(engine.check).not.toHaveBeenCalled()
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(1)
})

it("after a sleep, asks the engine to look, and restarts once the look offers the version again", async () => {
  const update = ready()
  sleep(3 * HOUR)
  want(update)
  expect(update.current()).toMatchObject({ doing: "installing" })
  expect(await restarted()).toBe(false)
  expect(engine.check).toHaveBeenCalledTimes(1)
  // The engine's answer is read: the release it found newest.
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(2)
  events.emit("update-available", offer("0.1.0-dev.421"))
  expect(await restarted()).toBe(true)
})

it("after a sleep, a Restart whose engine made no new look waits for the Person again", async () => {
  const state = looked()
  engine.check.mockResolvedValue(state)
  const update = updates(mine, engine)
  update.heard(state)
  events.emit("update-available", offer("0.1.0-dev.421"))
  events.emit("update-downloaded", offer("0.1.0-dev.421"))
  sleep(3 * HOUR)
  want(update)
  expect(update.current()).toMatchObject({ doing: "installing" })
  expect(await restarted()).toBe(false)
  // Its row has its Update again, not a word that never ends.
  expect(update.current()).toMatchObject({ state: "ready" })
  expect(update.current()).not.toHaveProperty("doing")
})

it("after a sleep, drops a version withdrawn since instead of restarting into it", async () => {
  const update = ready()
  sleep(3 * HOUR)
  want(update)
  await vi.advanceTimersByTimeAsync(0)
  events.emit("update-not-available", { version: "0.1.0-dev.420" })
  expect(update.current()).toMatchObject({ state: "none" })
  expect(await restarted()).toBe(false)
})

it("after a sleep, a Restart whose look fails restarts nothing, and says why", async () => {
  const update = ready()
  sleep(3 * HOUR)
  want(update)
  await vi.advanceTimersByTimeAsync(0)
  events.emit("error", new Error("net::ERR_INTERNET_DISCONNECTED\nmore"))
  expect(update.current()).toMatchObject({
    state: "failed",
    reason:
      "Could not check that 0.1.0-dev.421 is still out: net::ERR_INTERNET_DISCONNECTED",
  })
  expect(await restarted()).toBe(false)
  expect(quitInstalls()).toBe(false)
  // The next look readies it again, from the file already down, and
  // restarts nothing by itself: the Update ended with the failure.
  update.heard(looked())
  events.emit("update-available", offer("0.1.0-dev.421"))
  events.emit("update-downloaded", offer("0.1.0-dev.421"))
  expect(update.current()).toMatchObject({ state: "ready" })
  expect(await restarted()).toBe(false)
  expect(quitInstalls()).toBe(true)
})

it("after a sleep, a Restart waits for an engine that is away, as one that moves on the same Update, and looks once it is back", async () => {
  engine.check.mockRejectedValueOnce(new Error("Banda's engine is not running"))
  const update = ready()
  sleep(3 * HOUR)
  want(update)
  await vi.advanceTimersByTimeAsync(1000)
  // Its row still says Installing: nothing failed.
  expect(update.current()).toMatchObject({ doing: "installing" })
  // The engine is back, on its new copy, and still asks.
  update.heard({ running: "0.1.0-dev.421" })
  await vi.advanceTimersByTimeAsync(0)
  expect(engine.check).toHaveBeenCalledTimes(2)
  events.emit("update-available", offer("0.1.0-dev.421"))
  expect(await restarted()).toBe(true)
})

it("after a sleep, a Restart whose engine stays away says so", async () => {
  engine.check.mockRejectedValue(new Error("Banda's engine is not running"))
  const update = ready()
  sleep(3 * HOUR)
  want(update)
  await vi.advanceTimersByTimeAsync(2 * 60_000 + 1000)
  expect(update.current()).toMatchObject({
    state: "failed",
    reason:
      "Could not check that 0.1.0-dev.421 is still out: Banda's engine is not running",
  })
  expect(await restarted()).toBe(false)
})

it("an Update said while its version comes down restarts once it is down", async () => {
  const update = updates(mine, engine)
  update.heard(looked())
  events.emit("update-available", offer("0.1.0-dev.421"))
  expect(update.current()).toMatchObject({ state: "downloading" })
  // The engine asks while it comes down.
  want(update)
  events.emit("update-downloaded", offer("0.1.0-dev.421"))
  expect(await restarted()).toBe(true)
})

it("an Update whose download fails restarts nothing later", async () => {
  const update = updates(mine, engine)
  update.heard(looked())
  events.emit("update-available", offer("0.1.0-dev.421"))
  want(update)
  events.emit("error", new Error("net::ERR_CONNECTION_RESET"))
  vi.advanceTimersByTime(HOUR)
  update.heard(looked())
  events.emit("update-available", offer("0.1.0-dev.421"))
  events.emit("update-downloaded", offer("0.1.0-dev.421"))
  expect(update.current()).toMatchObject({ state: "ready" })
  expect(await restarted()).toBe(false)
})

it("an engine that asks from its start, as one that moved as the Person said, gets its restart once the version is down", async () => {
  const update = updates(mine, engine)
  // It says so in each state, until its time is past.
  update.heard({ ...looked(), wants_app: Date.now() + 60_000 })
  events.emit("update-available", offer("0.1.0-dev.421"))
  events.emit("update-downloaded", offer("0.1.0-dev.421"))
  expect(await restarted()).toBe(true)
})

it("an ask that is past restarts nothing", async () => {
  const update = ready()
  update.heard({ running: "0.1.0-dev.420", wants_app: Date.now() - 1 })
  expect(await restarted()).toBe(false)
  expect(update.current()).toMatchObject({ state: "ready" })
})

it("tells the engine each change of its update, and again an engine that has it not", async () => {
  const update = updates(mine, engine)
  const said = () => engine.app.mock.calls.map(([app]) => app.phase)
  // The engine that starts has nothing of the app: it hears it.
  update.heard(looked())
  expect(engine.app).toHaveBeenLastCalledWith({
    name: "Banda Dev",
    running: "0.1.0-dev.420",
    always: true,
    phase: "none",
  })
  events.emit("update-available", offer("0.1.0-dev.421"))
  events.emit("update-downloaded", offer("0.1.0-dev.421"))
  expect(said()).toEqual(["none", "downloading", "ready"])
  const has = {
    name: "Banda Dev",
    running: "0.1.0-dev.420",
    always: true,
    phase: "ready" as const,
    version: "0.1.0-dev.421",
  }
  // One that has what the app said hears nothing more.
  update.heard({ ...looked(), app: has })
  expect(said()).toHaveLength(3)
  // One that came back with nothing, as after it moved, hears it again.
  update.heard({ running: "0.1.0-dev.421" })
  expect(said()).toEqual(["none", "downloading", "ready", "ready"])
})

it("a download that fails does not hold the next look's, and a Restart waits for the version that comes down", async () => {
  const update = ready()
  sleep(3 * HOUR)
  // The engine is away as the Restart asks it, yet its look came: a newer
  // version comes down, and the Restart goes on into it.
  engine.check.mockRejectedValueOnce(new Error("Banda's engine is away"))
  want(update)
  update.heard(looked("0.1.0-dev.425"))
  events.emit("update-available", offer("0.1.0-dev.425"))
  await vi.advanceTimersByTimeAsync(0)
  expect(update.current()).toMatchObject({ state: "downloading" })
  // Its download fails: nothing restarts, and the next look takes it.
  events.emit("error", new Error("net::ERR_CONNECTION_RESET"))
  expect(update.current()).toMatchObject({ state: "none" })
  vi.advanceTimersByTime(HOUR)
  update.heard(looked("0.1.0-dev.425"))
  events.emit("update-available", offer("0.1.0-dev.425"))
  expect(update.current()).toMatchObject({ state: "downloading" })
  expect(updater.downloadUpdate).toHaveBeenCalledTimes(3)
  events.emit("update-downloaded", offer("0.1.0-dev.425"))
  expect(await restarted()).toBe(false)
})

it("takes nothing where the engine takes nothing", () => {
  const off = {
    running: "0.1.0-dev.420",
    off: 'machine.toml says updates = "off"',
  }
  const update = updates(mine, engine)
  update.heard(off)
  expect(updater.checkForUpdates).not.toHaveBeenCalled()
  expect(update.current()).toMatchObject({ state: "none" })
})

it("ignores looks while it restarts, so nothing deletes the version it installs", async () => {
  const update = ready()
  installer.relaunch.mockImplementationOnce(() => {
    // The engine's next look comes as the app quits.
    update.heard(looked("0.1.0-dev.425"))
    events.emit("update-available", offer("0.1.0-dev.425"))
    events.emit("update-not-available", { version: "0.1.0-dev.420" })
  })
  want(update)
  expect(await restarted()).toBe(true)
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(1)
  expect(updater.downloadUpdate).toHaveBeenCalledTimes(1)
  expect(update.current()).toMatchObject({
    state: "ready",
    version: "0.1.0-dev.421",
  })
  expect(installer.relaunch).toHaveBeenCalledTimes(1)
})

it("downloads nothing its installer cannot take, and says why", () => {
  installer.cannot = () =>
    "Banda cannot write /opt, so 0.1.0-dev.421 cannot install"
  const update = updates(mine, engine)
  update.heard(looked())
  events.emit("update-available", offer("0.1.0-dev.421"))
  expect(updater.downloadUpdate).not.toHaveBeenCalled()
  expect(update.current()).toMatchObject({
    state: "failed",
    reason: "Banda cannot write /opt, so 0.1.0-dev.421 cannot install",
  })
})

it("installs nothing at the quit at or below the version the launcher's entry starts", () => {
  ready()
  listed = join(folder, "banda-dev-0.1.0-dev.421-x86_64.AppImage")
  expect(quitInstalls()).toBe(false)
  listed = join(folder, "Banda Dev.AppImage")
  expect(quitInstalls()).toBe(true)
})

it("a look while one is ready shows nothing and drops nothing when it fails", async () => {
  const update = ready()
  vi.advanceTimersByTime(HOUR)
  update.heard(looked())
  expect(update.current()).toMatchObject({ state: "ready" })
  events.emit("error", new Error("net::ERR_INTERNET_DISCONNECTED"))
  expect(update.current()).toMatchObject({ state: "ready" })
})

it("keeps the widget on the bar in Banda as in Banda Dev", () => {
  const update = updates({ ...mine, which: "stable" }, engine)
  expect(update.current()).toMatchObject({ state: "none", always: true })
})

it("looks for nothing with BANDA_UPDATES=off, for trials and CI", () => {
  vi.stubEnv("BANDA_UPDATES", "off")
  const update = updates(mine, engine)
  expect(update.current()).toMatchObject({ state: "none", always: false })
  update.heard(looked())
  expect(updater.setFeedURL).not.toHaveBeenCalled()
  expect(updater.checkForUpdates).not.toHaveBeenCalled()
  expect(engine.check).not.toHaveBeenCalled()
})

it("reads again a minute later while the release lacks this system's files, as Windows' come after Linux's", () => {
  const update = updates(mine, engine)
  update.heard(looked())
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(1)
  const missing = Object.assign(new Error("0.1.0-dev.421 has no dev.yml yet"), {
    code: "ERR_UPDATER_CHANNEL_FILE_NOT_FOUND",
  })
  events.emit("error", missing)
  // One read waits at a time, however many errors come.
  events.emit("error", missing)
  vi.advanceTimersByTime(60_000)
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(2)
  for (let i = 0; i < 20; i++) {
    events.emit("error", missing)
    vi.advanceTimersByTime(60_000)
  }
  // At most fifteen, then the engine's next look.
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(16)
  expect(update.current()).toMatchObject({ state: "none" })
})

it("a look heard while a version downloads ends no wait for the newer one whose files come (#5831)", () => {
  const update = updates(mine, engine)
  update.heard(looked())
  events.emit("update-available", {
    ...offer("0.1.0-dev.421"),
    coming: "0.1.0-dev.425",
  })
  update.heard({ ...looked(), looked: Date.now() + 1 })
  vi.advanceTimersByTime(20 * 60_000)
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(1)
  events.emit("update-downloaded", offer("0.1.0-dev.421"))
  vi.advanceTimersByTime(60_000)
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(2)
})

it("a download that fails in the gap is not started again, and the newest is taken once its files come (#5831)", () => {
  const update = updates(mine, engine)
  update.heard(looked("0.1.0-dev.425"))
  const older = { ...offer("0.1.0-dev.421"), coming: "0.1.0-dev.425" }
  events.emit("update-available", older)
  events.emit(
    "error",
    Object.assign(new Error("ENOSPC: no space"), { code: "ENOSPC" })
  )
  vi.advanceTimersByTime(60_000)
  expect(updater.checkForUpdates).toHaveBeenCalledTimes(2)
  events.emit("update-available", older)
  expect(updater.downloadUpdate).toHaveBeenCalledTimes(1)
  expect(update.current()).toMatchObject({ state: "failed" })
  vi.advanceTimersByTime(60_000)
  events.emit("update-available", offer("0.1.0-dev.425"))
  expect(updater.downloadUpdate).toHaveBeenCalledTimes(2)
  expect(update.current()).toMatchObject({
    state: "downloading",
    version: "0.1.0-dev.425",
  })
})

it("on Windows, installs as an AppImage does, and the installer shows its window and starts the new Banda (ADR 0090, step 6)", async () => {
  vi.stubEnv("APPIMAGE", "")
  const platform = Object.getOwnPropertyDescriptor(process, "platform")!
  Object.defineProperty(process, "platform", { value: "win32" })
  try {
    listed = undefined
    const leaving = vi.fn()
    const update = ready(leaving)
    expect(quitInstalls()).toBe(true)
    // A newer release whose files are still coming takes it from no quit.
    events.emit("update-available", {
      ...offer("0.1.0-dev.421"),
      coming: "0.1.0-dev.425",
    })
    expect(quitInstalls()).toBe(true)
    want(update)
    expect(await restarted()).toBe(true)
    // Not silent: Banda has no window while the installer works.
    expect(updater.quitAndInstall).toHaveBeenCalledWith(false, true)
    expect(leaving).toHaveBeenCalled()
  } finally {
    Object.defineProperty(process, "platform", platform)
  }
})
