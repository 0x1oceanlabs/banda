/**
 * A file's bytes by the machine that has them (ADR 0106, decision 6).
 * `relayed` answers the byte host and the sandbox host: a URL that names
 * another machine goes to its engine through its forward, as it listens
 * now, so a link goes on working when ssh comes back on a new port, and
 * one that names none to this machine's engine. `saveCopy` is the device's
 * `save_file`, the same road for a copy the Person keeps, and for bytes the
 * page holds already, as a table's CSV. Main still reads no Project's path,
 * here or there: a URL's token is all it knows of the file.
 */
import { Readable } from "node:stream"
import type { Address } from "@banda/contract"
import {
  copyTo,
  Engine,
  namedBy,
  Refused,
  relay,
  writeWholeFrom,
} from "@banda/desktop-kit"
import { Effect } from "effect"
import { Hosts } from "./hosts"

/** Where an engine listens: its bytes are asked of its address alone,
 * with the token their URL carries. */
type At = Pick<Address, "url">

/** Where a machine's engine listens, or why it is not to be had. */
type Where = Effect.Effect<At, Refused, Engine | Hosts>

/** Where the engine that gave a token listens: this machine's, or another
 * machine's through its forward, which waits while that machine is away,
 * as a read may (ADR 0106, law 4). A URL can come from a page in a sandbox
 * that names any machine it likes, so a read never has a refused machine
 * tried again (`addressWhenBack`); only the Person opening one does. */
const engineOf = (machine: string | null): Where =>
  machine === null
    ? Engine.use((engine) => engine.address)
    : Hosts.use((hosts) => hosts.addressWhenBack(machine))

/** The answer to `request`, to `app://files` or `app://preview`. */
export const relayed = (request: Request) => relay(request, engineOf)

/** Where that engine listens now, and none while its machine is away: a
 * gesture goes now or says why not (ADR 0106, law 4). This machine is
 * never away, and its engine between runs is waited for: seconds. */
const engineNow = (
  machine: string | null
): Effect.Effect<At | undefined, never, Engine | Hosts> =>
  machine === null
    ? Engine.use((engine) => engine.address)
    : Hosts.use((hosts) => hosts.addressNow(machine))

/** The most a page hands main to save, in bytes: a table or a picture a
 * reply shows is far less, and a string of more would sit in main's memory
 * whole. */
export const MOST_SAVED = 50 * 1024 * 1024

/** Bytes the page holds, as a `data:` URL whose bytes are base64. */
const DATA = /^data:[^,;]*(?:;[^,;]*)*;base64,/

/** `name` as a file's name alone: no folder, no control character, never
 * empty. What else a disk refuses, the system's dialog says. */
export function safeName(name: string): string {
  const last = name.split(/[/\\]/).pop() ?? ""
  // eslint-disable-next-line no-control-regex
  const kept = last.replace(/[\u0000-\u001f\u007f]/g, "").trim()
  return /^\.*$/.test(kept) ? "Untitled" : kept
}

/**
 * Saves a copy on this device of what `url` names, the capability
 * `save_file` (ADR 0106, decision 6): `pick` asks the Person where,
 * offering `name` made safe (`safeName`). A byte-host URL names a file of
 * a machine's, whose bytes are fetched only then, from the machine that
 * has them; a `data:` URL holds bytes the page has already, as a table's
 * CSV, up to `MOST_SAVED`, refused before any dialog past it. Either lands
 * whole or not at all, so a link that ends halfway leaves nothing at the
 * place the Person picked. The address is asked again after the dialog,
 * since the Person may take a while and ssh come back on a new port.
 *
 * `away` while that machine is away, before the dialog or after it, and
 * if the link ended halfway and it is away by then; `canceled` when the
 * Person cancels, with no byte asked for. Fails, saying why, for a URL that
 * is neither, an engine that will not give the file, or a disk that
 * refuses it.
 */
export const saveCopy = (
  url: string,
  name: string,
  pick: (name: string) => Effect.Effect<string | null>
) =>
  DATA.test(url)
    ? saveHeld(url, safeName(name), pick)
    : saveFetched(url, safeName(name), pick)

/** Not saved, saying why. */
const unsaved = (error: unknown) =>
  new Refused({
    message: `The copy was not saved: ${error instanceof Error ? error.message : String(error)}`,
  })

/** The bytes of the `data:` URL `url`, saved where the Person picks. */
const saveHeld = (
  url: string,
  name: string,
  pick: (name: string) => Effect.Effect<string | null>
) =>
  Effect.gen(function* () {
    const base64 = url.slice(url.indexOf(",") + 1)
    if ((base64.length * 3) / 4 > MOST_SAVED)
      return yield* new Refused({
        message: `That is more than ${MOST_SAVED / 1024 / 1024} MB to save.`,
      })
    const path = yield* pick(name)
    if (path === null) return "canceled" as const
    yield* Effect.tryPromise({
      try: () =>
        writeWholeFrom(path, Readable.from([Buffer.from(base64, "base64")])),
      catch: unsaved,
    })
    return "saved" as const
  })

/** The file the byte-host URL `url` names, fetched from its machine once
 * the Person picked where. */
const saveFetched = (
  url: string,
  name: string,
  pick: (name: string) => Effect.Effect<string | null>
) =>
  Effect.gen(function* () {
    const named = namedBy(url)
    if (named?.route !== "b")
      return yield* new Refused({ message: "That is not a file's link." })
    if ((yield* engineNow(named.machine)) === undefined) return "away"
    const path = yield* pick(name)
    if (path === null) return "canceled"
    const address = yield* engineNow(named.machine)
    if (address === undefined) return "away"
    return yield* Effect.tryPromise({
      try: () => copyTo(named, address.url, path),
      catch: unsaved,
    }).pipe(
      Effect.as("saved" as const),
      Effect.catch((refused) =>
        Effect.flatMap(engineNow(named.machine), (now) =>
          now === undefined
            ? Effect.succeed<"saved" | "away">("away")
            : Effect.fail(refused)
        )
      )
    )
  })
