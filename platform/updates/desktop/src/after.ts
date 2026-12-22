/**
 * What starts Banda again once this Banda is gone, after an update: the
 * new AppImage on Linux, or the old one where that does not start, and
 * `open` of the new app on macOS.
 */
import { spawn, spawnSync } from "node:child_process"

/**
 * Runs `command` with `env` once this process is gone, so what it starts
 * gets the window and its lock. The shell first closes what it got open
 * from Banda (its profile's locks; on Linux this AppImage's folder).
 */
export function startAfter(
  command: readonly string[],
  env: NodeJS.ProcessEnv = process.env
): void {
  onceGone(START_AFTER, command, env)
}

/** Runs `script` with this Banda's pid and `args`, apart from Banda, so
 * it outlives it. */
function onceGone(
  script: string,
  args: readonly string[],
  env: NodeJS.ProcessEnv
): void {
  spawn("/bin/bash", ["-c", script, String(process.pid), ...args], {
    detached: true,
    stdio: "ignore",
    env,
  }).unref()
}

/** Once Banda is gone: the shell first closes what it got open from
 * Banda, then waits for process `$0` to end. `/dev/fd` lists the shell's
 * own descriptors on Linux and macOS alike. */
const ONCE_GONE = [
  'for fd in /dev/fd/*; do n=${fd##*/}; ((n > 2)) && eval "exec $n>&-"; done 2>/dev/null',
  'while kill -0 "$0" 2>/dev/null; do sleep 0.2; done',
]

/** `bash -c START_AFTER PID COMMAND…`: what `startAfter` runs. */
const START_AFTER = [...ONCE_GONE, 'exec "$@"'].join("; ")

/** `bash -c <it> PID BUNDLE VERSION OPEN…`: once process PID is gone and
 * the app at BUNDLE is VERSION, as Squirrel.Mac's ShipIt swaps it after
 * Banda, runs OPEN…; after 30 s, with the app as it is. */
export const AFTER_SWAP = [
  ...ONCE_GONE,
  "n=0",
  'until [[ $(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$1/Contents/Info.plist" 2>/dev/null) == "$2" ]] || ((n++ >= 150)); do sleep 0.2; done',
  "shift 2",
  'exec "$@"',
].join("; ")

/** Runs `command` once this Banda is gone and Squirrel.Mac swapped the
 * app at `bundle` to `version`. */
export function startAfterSwap(
  bundle: string,
  version: string,
  command: readonly string[]
): void {
  onceGone(AFTER_SWAP, [bundle, version, ...command], process.env)
}

/** How many fifths of a second the new AppImage has to end badly in for
 * the old one to start in its place: fifteen seconds. */
const STARTS_IN = 75

/** What the old AppImage is told with, as it starts in the new one's
 * place: the file that did not start. */
export const FELL_BACK = "BANDA_UPDATE_FELL_BACK"

/**
 * `bash -c <it> PID NEW OLD ARGS…`: starts NEW once process PID is gone,
 * and OLD if NEW ends badly within `startsIn` fifths of a second, as one
 * that cannot start does. One the Person closed ended well. OLD hears
 * which file it stands in for (`FELL_BACK`).
 */
export const startOrScript = (startsIn = STARTS_IN): string =>
  [
    ...ONCE_GONE,
    "new=$1; old=$2; shift 2",
    '"$new" "$@" & child=$!',
    `n=0; while kill -0 $child 2>/dev/null && ((n < ${startsIn})); do sleep 0.2; n=$((n + 1)); done`,
    "kill -0 $child 2>/dev/null && exit 0",
    "wait $child && exit 0",
    `${FELL_BACK}="$new" exec "$old" "$@"`,
  ].join("; ")

/**
 * Starts the AppImage at `image`, with this Banda's arguments, once this
 * Banda is gone, so the new one gets the window and its lock; and the one
 * at `old` if that does not start. Not `app.relaunch`: its helper runs
 * from this AppImage, unmounted as Banda exits. An AppImage keeps the
 * APPIMAGE and APPDIR it is given, so the new one gets none, and sets its
 * own.
 */
export function startAfterOr(image: string, old: string): void {
  onceGone(startOrScript(), [image, old, ...imageArgs()], imageEnv())
}

/** Starts the AppImage at `image` again, with this Banda's arguments,
 * once this Banda is gone, as `startAfterOr` does with none to fall back
 * on: Quit and reopen's, from an AppImage (#3591). */
export function startImageAgain(image: string): void {
  startAfter([image, ...imageArgs()], imageEnv())
}

const NO_SANDBOX = "--no-sandbox"

/** Whether this AppImage's AppRun added `--no-sandbox`, as it does where
 * `unshare -Ur true` fails; else the Person gave it. Asked as Banda
 * starts, as AppRun just did: the system may answer otherwise later. */
const added =
  !!process.env.APPIMAGE &&
  process.argv.includes(NO_SANDBOX) &&
  spawnSync("unshare", ["-Ur", "true"], { stdio: "ignore" }).status !== 0

/** This Banda's arguments without what AppRun added: the AppImage started
 * asks the system anew whether Chromium's sandbox can run there. */
function imageArgs(): string[] {
  const args = process.argv.slice(1)
  return added ? args.filter((one) => one !== NO_SANDBOX) : args
}

/** The lists of folders AppRun puts its AppImage's own in front of. */
const IMAGE_LISTS = [
  "PATH",
  "LD_LIBRARY_PATH",
  "XDG_DATA_DIRS",
  "GSETTINGS_SCHEMA_DIR",
]

/** A folder of an AppImage that runs, mounted or extracted: it goes as
 * the AppImage ends. */
const IN_IMAGE = /\/(\.mount_|appimage_extracted_)/

/** This process's environment without what its AppImage set, or one it
 * was updated from: the AppImage started sets its own. */
function imageEnv(): NodeJS.ProcessEnv {
  const env = { ...process.env }
  for (const name of ["APPIMAGE", "APPDIR", "ARGV0", "OWD"]) delete env[name]
  for (const name of IMAGE_LISTS) {
    const left = env[name]?.split(":").filter((one) => !IN_IMAGE.test(one))
    if (left?.length) env[name] = left.join(":")
    else delete env[name]
  }
  return env
}
