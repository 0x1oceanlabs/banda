/**
 * Whether this window runs without Chromium's sandbox, which its pages
 * are then missing, and the one step that brings it back. Only the window
 * knows how it was started, so main reads it here. What the step is, and
 * whether the Person took it, is `banda browser setup --window`'s to say
 * (`apps/browser/engine/src/window.rs`). The pages open all the same: the
 * browser only says it (the Pane's line, Settings → Browser's row).
 */
import { execFile } from "node:child_process"
import { realpathSync, watch } from "node:fs"
import { join } from "node:path"
import { promisify } from "node:util"
import type { BrowserNews } from "@banda/browser-pane/desktop"
import type { WindowStep } from "@banda/contract/browser"
import { Effect, Queue, Schedule, type Scope } from "effect"
import { app } from "electron"

/** Whether this window, Banda's app and no checkout's, runs so. */
export function unsandboxed(): boolean {
  return (
    process.platform === "linux" &&
    app.isPackaged &&
    (app.commandLine.hasSwitch("no-sandbox") || turnedOff())
  )
}

/** Whether whoever started it turned the sandbox off for every Electron. */
const turnedOff = () => Boolean(process.env.ELECTRON_DISABLE_SANDBOX)

/** The AppImage this window runs from, which the step is for: none where
 * it runs from no such file, as from a package, or where the sandbox was
 * turned off, which no step undoes. One started from another AppImage's
 * shell keeps that one's name, and its folder, which this does not run
 * from. */
export function ownImage(): string | undefined {
  const { APPIMAGE, APPDIR } = process.env
  if (!APPDIR || turnedOff()) return undefined
  // The system says where a program runs from with its links followed.
  const own = process.execPath.startsWith(join(realOf(APPDIR), "/"))
  return own ? APPIMAGE : undefined
}

/** `path` with its links followed; as it is, where it is not there. */
function realOf(path: string): string {
  try {
    return realpathSync(path)
  } catch {
    return path
  }
}

/** Where AppArmor keeps its profiles, which the step writes one of. */
const PROFILES = "/etc/apparmor.d"

/** How long the folder is still before the step is looked at again. */
const STILL = 300

/** How long until a step that could not be told is looked at again. */
const AGAIN = "1 minute"

/** How the step is looked at and heard of; a test's own. */
export type Looks = {
  /** Whether the system refuses this window a sandbox. Where it does not,
   * whoever started the window turned it off, which no step undoes. */
  refused: () => Promise<boolean>
  /** When this window started, in milliseconds since the epoch. */
  started: number
  /** Where the step stands for the AppImage `image`. */
  check: (image: string) => Promise<WindowStep>
  /** Calls `changed` as the step may have been taken; returns how to
   * stop. */
  changes: (changed: () => void) => () => void
}

const run = promisify(execFile)

const LOOKS: Looks = {
  started: performance.timeOrigin,
  // As AppRun asks before it starts a window without its sandbox. A step
  // taken since is another start's: it changes nothing for this one.
  refused: () =>
    run("unshare", ["-Ur", "true"]).then(
      () => false,
      () => true
    ),
  check: async (image) => {
    // The app's own `banda`, of this build, which ends at once.
    const program = join(process.resourcesPath, "banda")
    const asked = ["browser", "setup", "--window", image, "--check"]
    return JSON.parse((await run(program, asked)).stdout) as WindowStep
  },
  changes: (changed) => {
    let timer: NodeJS.Timeout | undefined
    const watcher = watch(PROFILES, () => {
      clearTimeout(timer)
      timer = setTimeout(changed, STILL)
    })
    watcher.on("error", () => watcher.close())
    return () => {
      clearTimeout(timer)
      watcher.close()
    }
  },
}

/**
 * Says to `tell` where the step stands for the AppImage `imageNow` names,
 * first and as it changes, while its scope is open. With no AppImage there
 * is none, nor where the system refuses no sandbox.
 */
export const followStep = (
  imageNow: () => string | undefined,
  tell: (step: WindowStep) => void,
  { refused, started, check, changes }: Looks = LOOKS
): Effect.Effect<void, never, Scope.Scope> =>
  Effect.gen(function* () {
    const refuses = yield* Effect.promise(refused)
    // Read once main is up: an update that did not start is put back then,
    // and the file has its old name again.
    const image = imageNow()
    if (!image || !refuses) return tell({ state: "none" })
    // Heard before the first look, so none is missed between them.
    const changed = yield* Queue.unbounded<void>()
    yield* Effect.acquireRelease(
      Effect.try(() => changes(() => Queue.offerUnsafe(changed, undefined))),
      (stop) => Effect.sync(stop)
    ).pipe(
      Effect.catch((error) =>
        Effect.logWarning(`Banda does not watch ${PROFILES}`, error)
      )
    )
    let last: WindowStep | undefined
    while (true) {
      // A busy machine may not run it the first time.
      const found = yield* Effect.tryPromise(() => check(image)).pipe(
        Effect.retry({ times: 3, schedule: Schedule.spaced("2 seconds") }),
        Effect.catch((error) =>
          Effect.logWarning("Banda did not find its window's step", error).pipe(
            Effect.as(undefined)
          )
        )
      )
      // Where it cannot be told what was said stays, and it is looked at
      // again in a while.
      const stands = found ?? last ?? { state: "none" }
      // One taken before this start did not help it: it is taken again.
      const step: WindowStep =
        stands.state === "taken" && stands.at < started
          ? { state: "needed", line: stands.line }
          : stands
      if (step.state !== last?.state) tell(step)
      last = step
      const next = Queue.take(changed)
      yield* found ? next : Effect.timeoutOption(next, AGAIN)
    }
  })

/** The step as it stands now; none while nothing is known, and where the
 * window has its sandbox. */
let now: BrowserNews | undefined

export const sandboxNews = () => now

/** Keeps the step of this window, and tells every page of it. */
export const keepSandbox = (
  tell: (news: BrowserNews) => void
): Effect.Effect<void, never, Scope.Scope> =>
  Effect.suspend(() =>
    unsandboxed()
      ? followStep(ownImage, (step) => {
          now = { kind: "unsandboxed", step }
          tell(now)
        })
      : Effect.void
  )
