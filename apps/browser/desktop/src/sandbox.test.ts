import { vi } from "vitest"
const { app, switches } = vi.hoisted(() => {
  const switches = new Set<string>()
  const commandLine = { hasSwitch: (name: string) => switches.has(name) }
  return { switches, app: { isPackaged: true, commandLine } }
})
vi.mock("electron", () => ({ app }))
import {
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  symlinkSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { expect, it } from "@effect/vitest"
import type { WindowStep } from "@banda/contract/browser"
import { type Duration, Effect } from "effect"
import { TestClock } from "effect/testing"
import { afterEach } from "vitest"
import { followStep, type Looks, ownImage, unsandboxed } from "./sandbox"

const IMAGE = "/home/person/Apps/banda-0.1.0-x86_64.AppImage"
const NEEDED = {
  state: "needed",
  line: `banda browser setup --window '${IMAGE}'`,
} as const
const TAKEN = { ...NEEDED, state: "taken", at: 2000 } as const
/** Taken before this window started. */
const BEFORE = { ...TAKEN, at: 500 } as const

/** A system where the step stands as `at` says; `now` changes it, and says
 * so. */
function system(state: WindowStep | Error) {
  let changed: (() => void) | undefined
  const looks: Looks = {
    refused: () => Promise.resolve(true),
    started: 1000,
    check: () =>
      state instanceof Error ? Promise.reject(state) : Promise.resolve(state),
    changes: (heard) => {
      changed = heard
      return () => (changed = undefined)
    },
  }
  const at = (next: typeof state) => void (state = next)
  const now = (next: typeof state) => {
    at(next)
    changed?.()
  }
  return { looks, at, now, watched: () => changed !== undefined }
}

afterEach(() => {
  vi.unstubAllGlobals()
  vi.unstubAllEnvs()
  switches.clear()
  app.isPackaged = true
})

it("only Banda's app on Linux that was started so runs without the sandbox", () => {
  vi.stubGlobal("process", { ...process, env: {}, platform: "linux" })
  expect(unsandboxed()).toBe(false)
  switches.add("no-sandbox")
  expect(unsandboxed()).toBe(true)
  app.isPackaged = false
  expect(unsandboxed()).toBe(false)
  app.isPackaged = true
  vi.stubGlobal("process", { ...process, env: {}, platform: "darwin" })
  expect(unsandboxed()).toBe(false)
  switches.clear()
  vi.stubGlobal("process", {
    ...process,
    env: { ELECTRON_DISABLE_SANDBOX: "1" },
    platform: "linux",
  })
  expect(unsandboxed()).toBe(true)
})

it("the step is for the AppImage this window runs from, and none where the sandbox was turned off", () => {
  const from = (env: NodeJS.ProcessEnv) =>
    vi.stubGlobal("process", {
      ...process,
      env,
      execPath: "/tmp/.mount_banda1/banda",
    })
  from({ APPIMAGE: IMAGE, APPDIR: "/tmp/.mount_banda1" })
  expect(ownImage()).toBe(IMAGE)
  // Its folder may be reached by a link.
  const folder = mkdtempSync(join(tmpdir(), "banda-image-"))
  mkdirSync(join(folder, "mount"))
  symlinkSync(join(folder, "mount"), join(folder, "link"))
  vi.stubGlobal("process", {
    ...process,
    env: { APPIMAGE: IMAGE, APPDIR: join(folder, "link") },
    execPath: join(realpathSync(folder), "mount/banda"),
  })
  expect(ownImage()).toBe(IMAGE)
  rmSync(folder, { recursive: true })
  // Started from another AppImage's shell, it has that one's.
  from({ APPIMAGE: "/home/person/Editor.AppImage", APPDIR: "/tmp/.mount_ed" })
  expect(ownImage()).toBeUndefined()
  from({})
  expect(ownImage()).toBeUndefined()
  from({
    APPIMAGE: IMAGE,
    APPDIR: "/tmp/.mount_banda1",
    ELECTRON_DISABLE_SANDBOX: "1",
  })
  expect(ownImage()).toBeUndefined()
})

/** Follows `image`'s step in `on`: what it says, and a while going by. */
const following = (
  on: ReturnType<typeof system>,
  image: string | undefined = IMAGE
) =>
  Effect.gen(function* () {
    const said: WindowStep[] = []
    yield* Effect.forkScoped(
      followStep(
        () => image,
        (step) => said.push(step),
        on.looks
      )
    )
    const goes = (time: Duration.Input = 0) =>
      Effect.gen(function* () {
        for (let i = 0; i < 5; i++) {
          yield* TestClock.adjust(time)
          yield* Effect.promise(() => new Promise((done) => setImmediate(done)))
        }
      })
    yield* goes()
    return { said, goes }
  })

it.effect("the step is said with its line, and again as it is taken", () => {
  const on = system(NEEDED)
  return Effect.gen(function* () {
    yield* Effect.scoped(
      Effect.gen(function* () {
        const { said, goes } = yield* following(on)
        expect(said).toEqual([NEEDED])
        // Another program's profile changes nothing.
        on.now(NEEDED)
        yield* goes()
        on.now(BEFORE)
        yield* goes()
        // A look that fails is tried again, and what was said stays.
        on.now(new Error("busy"))
        yield* goes("2 seconds")
        expect(said).toEqual([NEEDED])
        on.now(TAKEN)
        yield* goes()
        expect(said).toEqual([NEEDED, TAKEN])
      })
    )
    expect(on.watched()).toBe(false)
  })
})

it.effect(
  "a look that fails as the machine is busy is tried again, and then in a while",
  () =>
    Effect.gen(function* () {
      const on = system(new Error("busy"))
      const { said, goes } = yield* following(on)
      expect(said).toEqual([])
      yield* goes("2 seconds")
      expect(said).toEqual([{ state: "none" }])
      on.at(NEEDED)
      yield* goes("20 seconds")
      expect(said).toEqual([{ state: "none" }, NEEDED])
    }).pipe(Effect.scoped)
)

it.effect(
  "there is no step with no AppImage, on a system that has none, or where it cannot be told; one taken before this start did not help it, and is asked for again",
  () =>
    Effect.gen(function* () {
      const none = [{ state: "none" }]
      for (const [image, at, says] of [
        ["", NEEDED, none],
        [IMAGE, { state: "none" }, none],
        [IMAGE, new Error("no program"), none],
        [IMAGE, BEFORE, [NEEDED]],
      ] as const) {
        const { said, goes } = yield* following(system(at), image)
        yield* goes("2 seconds")
        expect(said).toEqual(says)
      }
    }).pipe(Effect.scoped)
)

it.effect(
  "a window whose sandbox the system does not refuse was started so: there is no step to ask for again and again",
  () =>
    Effect.gen(function* () {
      const on = system(TAKEN)
      on.looks.refused = () => Promise.resolve(false)
      const { said } = yield* following(on)
      expect(said).toEqual([{ state: "none" }])
      expect(on.watched()).toBe(false)
    }).pipe(Effect.scoped)
)

it.effect("a folder that cannot be watched leaves the step as it was", () =>
  Effect.gen(function* () {
    const on = system(NEEDED)
    on.looks.changes = () => {
      throw new Error("no such folder")
    }
    const { said } = yield* following(on)
    expect(said).toEqual([NEEDED])
  }).pipe(Effect.scoped)
)
