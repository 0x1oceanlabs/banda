/**
 * A file's URL (ADR 0073, decision 5; ADR 0106, decision 6), kept fresh.
 * The engine of the Pane's session gives a token for a file
 * (`bytes.issue`), which serves it for an hour, or until that engine
 * restarts; the device reads it there, the desktop by relaying the URL
 * to that engine, a browser at its door (`bytesBy`). So
 * a Pane keeps its file's path, never the URL, and asks again before the
 * hour ends, and once its engine restarted.
 */
import { useEffect, useMemo, useState } from "react"
import { type Engine, Lost, type Params, type ProjectId } from "@banda/contract"
import type { BytesUse } from "@banda/core"

/** How a URL is asked for: the engine gives a token for a path, or
 * refuses it, and it fails with `Lost` where no answer came. A Mint may
 * answer more than a URL, as a Visual's says when its engine is older than
 * the dress. */
export type Mint<T = string> = (path: string) => Promise<T | null>

/** What a token is for: any file's bytes, a picture's, a video's or a
 * sound's alone, or a page for a frame (`bytes.issue`). */
export type Use = Params<"bytes.issue">["use"]

/** What a token's URL is for, as the device names it (`BytesUse`). */
export type Route = BytesUse

/** How long after one URL the next is asked for: within its hour. */
const RENEW = 50 * 60 * 1000
/** How often the clock is looked at for that. */
const LOOK = 30 * 1000

/** The sessions whose tokens this device reads, each with its machine's
 * name, or null for this machine (`relayBytesFrom`). */
const relayed = new WeakMap<Engine, string | null>()

/** The machine whose tokens of `engine` this device reads, as `relayed`
 * keeps it, or undefined for none: a Copy's view (`Engine.in`) is its
 * session's. */
const machineOf = (engine: Engine): string | null | undefined =>
  relayed.get(engine.in(undefined))

/** How this device names a token's URL: the device port's `bytes`, given
 * once as the page starts (`bytesBy`). None before, as in tests. */
let address: (
  token: string,
  use: Route,
  machine: string | null
) => string | null = () => null

/** Takes how this device names a file's URL (the device port's `bytes`):
 * the desktop on its own hosts, a browser at each machine's door. */
export function bytesBy(made: typeof address): void {
  address = made
}

/**
 * This device reads the tokens of `engine` (ADR 0106, steps 4b and 4c):
 * this window's own engine, or, with `machine`, that machine's by this
 * device's name for it. A session not given here gets no URL, so no
 * token of another machine's goes to this one's engine.
 */
export function relayBytesFrom(
  engine: Engine,
  machine: string | null = null
): void {
  relayed.set(engine, machine)
}

/**
 * The URL that names the token `token` for `use`, which machine
 * `machine`'s engine gave, or this machine's with none, as this device
 * reads it (`bytesBy`); none where it reaches no such machine. It is the
 * one place a URL is made. It is never kept (ADR 0106, law 2).
 */
export function bytesUrl(
  token: string,
  use: Route,
  machine: string | null = null
): string | null {
  return address(token, use, machine)
}

/** The URL of what `engine`, a Pane's session, gave the token `token`
 * for, for `use`: a page as a frame loads it, as a Visual's
 * (`agents.visual_link`), or a picture, as a message's (`agents.image`);
 * none for a session this device does not read (`relayBytesFrom`). */
export function tokenUrl(
  engine: Engine,
  token: string,
  use: Route
): string | null {
  const machine = machineOf(engine)
  return machine === undefined ? null : bytesUrl(token, use, machine)
}

/** Whether this device reads the tokens of `engine` (`relayBytesFrom`)
 * and names a URL for its machine: where it does not, a Pane asks for
 * bytes in base64. */
export function readsTokensOf(engine: Engine): boolean {
  return tokenUrl(engine, "", "media") !== null
}

/**
 * How a Pane on `engine`, its session, asks for a URL of a file in
 * Project `project`, for `use`: the path relative to the Project's folder
 * or whole, as the Person reads it; null when the engine refuses it. None
 * for a session this device does not read (`relayBytesFrom`).
 */
export function fileMint(
  engine: Engine,
  project: ProjectId,
  use: Use = "file"
): Mint | null {
  const machine = machineOf(engine)
  if (machine === undefined) return null
  return (path) =>
    engine.call("bytes.issue", { path, use }, { project }).then(
      ({ token }) => bytesUrl(token, use, machine),
      (error: unknown) => {
        if (error instanceof Lost) throw error
        return null
      }
    )
}

/**
 * Hears each restart of `engine` after the first boot it says: a new boot
 * ends every token the last one gave. Returns how to stop.
 */
export function onRestart(engine: Engine, heard: () => void): () => void {
  let boot: string | undefined
  return engine.watch((status) => {
    if (status.state !== "open") return
    if (boot !== undefined && boot !== status.boot) heard()
    boot = status.boot
  })
}

/** How many times `engine` restarted since this mounted: what is made
 * by its tokens is made again as it changes. */
export function useRestarts(engine: Engine): number {
  const [restarts, setRestarts] = useState(0)
  useEffect(
    () => onRestart(engine, () => setRestarts((was) => was + 1)),
    [engine]
  )
  return restarts
}

/** `fileMint`'s, made again as `engine` restarts, so what asked with it
 * asks again. */
export function useFileMint(
  engine: Engine,
  project: ProjectId,
  use: Use = "file"
): Mint | null {
  const restarts = useRestarts(engine)
  return useMemo(
    () => fileMint(engine, project, use),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- made again on purpose
    [engine, project, use, restarts]
  )
}

/**
 * Runs `ask` now, and again each time `RENEW` has gone by the clock: a
 * timer stands still while the computer sleeps, and a token's hour does
 * not (#3856). An `ask` that fails is run again at the next look, and so
 * is any once the clock was set back. Returns how to stop.
 */
export function renewing(ask: () => Promise<unknown>): () => void {
  let asked: number | undefined
  const look = () => {
    const now = Date.now()
    if (asked !== undefined && now >= asked && now - asked < RENEW) return
    asked = now
    ask().catch(() => (asked = undefined))
  }
  look()
  const timer = setInterval(look, LOOK)
  return () => clearInterval(timer)
}

/**
 * The URL `mint` gives `path`, asked for again before it expires, so a
 * Pane that stays open never holds a dead one, and as `version` changes,
 * as when the file changed on disk: the URL it had stays till then.
 * Undefined while it is first asked for; null when it is refused, and
 * with no `mint` or no `path`.
 */
export function useMinted<T = string>(
  mint: Mint<T> | null,
  path: string | null,
  version?: number
): T | null | undefined {
  const [given, setGiven] = useState<{
    mint: Mint<T>
    path: string
    url: T | null
  }>()
  useEffect(() => {
    if (!mint || path === null) return
    let current = true
    const take = (url: T | null) => {
      if (current) setGiven({ mint, path, url })
    }
    const stop = renewing(() =>
      mint(path).then(take, (error: unknown) => {
        // No answer, as just after a sleep: the URL it had stays.
        if (error instanceof Lost) throw error
        take(null)
      })
    )
    return () => {
      current = false
      stop()
    }
  }, [mint, path, version])
  if (!mint || path === null) return null
  return given?.mint === mint && given.path === path ? given.url : undefined
}

/**
 * A URL for the file at `path` in Project `project` that the Person
 * opens in a Pane on `engine`, its session (`useFileMint`), for `use`,
 * asked for again as `version` changes and as the engine restarts.
 * Undefined while it is first asked for; null when it is refused, and
 * where no URL is made.
 */
export function useFileUrl(
  engine: Engine,
  project: ProjectId,
  path: string | null,
  version?: number,
  use: Use = "file"
): string | null | undefined {
  return useMinted(useFileMint(engine, project, use), path, version)
}
