/**
 * The ad blocker's lists, as the driver keeps them for a machine's tabs
 * and the window for the Person's (#5332): read from the file they are
 * kept in, and fetched again once a day old. Its holder gives how an
 * engine of its own kind is read and built, so this loads no library.
 */
import { readFile, rename, stat, writeFile } from "node:fs/promises"
import { setTimeout as sleep } from "node:timers/promises"
import { messageOf } from "./refusal"

/** How long lists are used before they are fetched again. */
const FRESH = 24 * 60 * 60 * 1000
/** How long after a fetch that failed the next one may start. */
const AGAIN = 60 * 1000
/** How long one file's fetch may take. */
const FETCHING = 30 * 1000
/** How long `ready` waits for the first lists there are. */
const WAITED = 2_000

export type Lists<Engine> = {
  /** The lists, or none while the first are fetched or where none came. */
  now(): Engine | null
  /** Reads the lists kept, and fetches them behind when they are a day
   * old. With none kept it waits for the first fetch, `WAITED` at most. */
  ready(): Promise<void>
}

export function keptLists<Engine extends { serialize(): Uint8Array }>({
  kept,
  read,
  build,
  log,
  came,
  fetcher = fetch,
}: {
  /** The file they are kept in; none keeps them while this runs alone. */
  kept: string | undefined
  /** The engine `serialize` wrote; it throws for any other bytes. */
  read(bytes: Uint8Array): Engine
  /** The engine of the lists fetched by `got`. */
  build(got: (url: string) => Promise<Response>): Promise<Engine>
  log(line: string): void
  /** Told as `now` has another engine, read or fetched. */
  came?: (() => void) | undefined
  fetcher?: typeof fetch
}): Lists<Engine> {
  let engine: Engine | null = null
  /** When the lists in `engine` were fetched, and the last try began. */
  let from = 0
  let tried = 0
  let reading: Promise<void> | undefined
  let fetching: Promise<void> | undefined
  let waited: Promise<void> | undefined

  const take = (next: Engine, at: number) => {
    engine = next
    from = at
    came?.()
  }
  const readKept = async () => {
    if (!kept) return
    // None there, or another version's: they are fetched.
    const about = await stat(kept)
    take(read(await readFile(kept)), about.mtimeMs)
  }
  const refresh = async () => {
    let dropped = 0
    // A server's error page is no list.
    const got = async (url: string) => {
      const answer = await fetcher(url, {
        signal: AbortSignal.timeout(FETCHING),
      })
      // Ghostery may drop a list this version of its library names: a
      // machine with none kept does without it, but not without most.
      if (answer.status === 404 && url.endsWith(".txt") && ++dropped <= 2) {
        log(`the blocker does without ${url}: it is gone`)
        return new Response("")
      }
      if (!answer.ok) throw new Error(`${url} answered ${answer.status}`)
      return answer
    }
    const next = await build(got)
    take(next, Date.now())
    if (!kept) return
    // Whole or not at all: its holder may end as it writes.
    await writeFile(`${kept}.new`, next.serialize())
    await rename(`${kept}.new`, kept)
  }

  return {
    now: () => engine,
    ready: async () => {
      await (reading ??= readKept().catch(() => {}))
      const now = Date.now()
      if (now - from > FRESH && now - tried > AGAIN) {
        tried = now
        fetching ??= refresh()
          .catch((error: unknown) =>
            log(`the blocker's lists were not fetched: ${messageOf(error)}`)
          )
          .finally(() => (fetching = undefined))
      }
      if (!engine && fetching)
        await (waited ??= Promise.race([
          fetching,
          sleep(WAITED, undefined, { ref: false }),
        ]))
    },
  }
}
