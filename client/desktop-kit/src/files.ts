/**
 * The byte host, `app://files`, and the sandbox host, `app://preview`
 * (ADR 0073, decision 5), as main relays them to the engine that gave
 * their tokens (ADR 0106, decision 6). The page asks the engine of the
 * Pane's session for a token (`bytes.issue`), and a URL names it, and
 * the machine it came from when that is not this one; main carries the
 * request to that engine's `/b/<token>` or `/p/<token>`, and its answer
 * back as it came. Main reads no file for it, and finds no Project's
 * folder: the engine serves the one file the token was given for, and
 * says how, its type, its ranges and a page's sandbox. The page's rules
 * for the two hosts stay as they were. Bytes going up take a third host,
 * `app://upload`, to the engine's `/u/<token>` by a PUT (P4-2).
 */
import { type IncomingMessage, request as asking } from "node:http"
import { request as askingSafely } from "node:https"
import { Readable } from "node:stream"
import type { ReadableStream as NodeWeb } from "node:stream/web"
import type { Address } from "@banda/contract"
import { Effect } from "effect"
import { writeWholeFrom } from "./whole"

/** The hosts of `app://` main relays, each by its route on the engine
 * and the methods it takes: a file's bytes, in ranges, and a page, into a
 * frame alone, are read; bytes go up by a token a module's command gave
 * (P4-2), by a PUT, its CORS preflight before it, as the page's origin is
 * not the upload host's. */
export const HOSTS: Readonly<
  Record<string, { route: string; methods: readonly string[] }>
> = {
  files: { route: "b", methods: ["GET", "HEAD"] },
  preview: { route: "p", methods: ["GET", "HEAD"] },
  upload: { route: "u", methods: ["PUT", "OPTIONS"] },
}

/**
 * What main passes on of a request: its range, and what tells a frame's
 * navigation from a page's fetch or a picture (the engine's `into_frame`).
 * Nothing else goes, and main adds nothing of its own, as a client that
 * fetches would.
 */
const PASSED = [
  "range",
  // What bytes going up say of themselves, and their preflight asks.
  "content-length",
  "content-type",
  "access-control-request-method",
  "access-control-request-headers",
  "accept",
  "origin",
  "sec-fetch-dest",
  "sec-fetch-mode",
  "upgrade-insecure-requests",
]

/** What a connection says of itself alone, which no relay passes on. */
const HOP = new Set(["connection", "keep-alive", "transfer-encoding"])

/** A URL's path: a token, which the engine gives in letters and digits,
 * and before it the machine that gave it, when that is not this one, in
 * the letters a name in `hosts.toml` takes. */
const NAMED = /^\/(?:([a-z0-9-]+)\/)?([\w-]+)$/

const missing = () => new Response("Not found", { status: 404 })

/** What a URL of the hosts main relays names. */
export type Named = {
  /** This device's name for the machine whose engine gave the token, as
   * `hosts.toml` says it; none for this machine. It means nothing past
   * this device, which is why no URL is ever kept (ADR 0106, law 2). */
  machine: string | null
  /** The engine's route for it: `b`, a file's bytes, `p`, a page, or `u`,
   * bytes going up. */
  route: string
  token: string
}

/**
 * What `url` names: `app://<host>/<token>` a token of this machine's
 * engine, and `app://<host>/<machine>/<token>` one of that machine's, for
 * each host main relays (`files`, `preview`, `upload`). None for a URL
 * of another host, or with no token, more parts or a query. A fragment
 * stays on the device, as a page's first look does (`lookedAt`).
 */
export function namedBy(url: string): Named | null {
  if (!URL.canParse(url)) return null
  const asked = new URL(url)
  const host = Object.hasOwn(HOSTS, asked.host) ? HOSTS[asked.host] : null
  const [, machine = null, token] = NAMED.exec(asked.pathname) ?? []
  if (!host || !token || asked.search) return null
  return { machine, route: host.route, token }
}

/** Where the engine listening at `address` serves `named`: over plain
 * HTTP at its `ws://` URL, on this machine's loopback, its own or another
 * machine's through its forward; over HTTPS at a `wss://` one, another
 * machine's door on the tailnet. */
export function relayedTo(named: Named, address: string): URL {
  const engine = new URL(address)
  engine.protocol = engine.protocol === "wss:" ? "https:" : "http:"
  return new URL(`/${named.route}/${named.token}`, engine)
}

/** `answer`, the engine's, as the page's request gets it: its status,
 * its headers but the connection's own, and its body as it comes. */
function relayed(answer: IncomingMessage, head: boolean): Response {
  const headers = new Headers()
  for (const [name, value] of Object.entries(answer.headers))
    if (value !== undefined && !HOP.has(name))
      for (const one of [value].flat()) headers.append(name, one)
  const status = answer.statusCode ?? 502
  const empty = head || status === 204 || status === 304
  if (empty) answer.resume()
  return new Response(
    empty ? null : (Readable.toWeb(answer) as ReadableStream<Uint8Array>),
    { status, headers }
  )
}

/** What the engine at `to` answers `request`, asked with only what
 * `PASSED` names of its headers. Electron gives a handler's `request` no
 * sign that the page gave up. It cancels the answer's body instead, as for
 * a video that seeks elsewhere, and that ends the connection. */
function ask(to: URL, request: Request): Promise<Response> {
  const headers: Record<string, string> = {}
  for (const name of PASSED) {
    const value = request.headers.get(name)
    if (value !== null) headers[name] = value
  }
  return new Promise((answered, failed) => {
    const asks = to.protocol === "https:" ? askingSafely : asking
    const going = asks(to, { method: request.method, headers }, (answer) =>
      answered(relayed(answer, request.method === "HEAD"))
    )
    going.on("error", failed)
    // Bytes going up are passed on as main is given them.
    if (request.method === "PUT" && request.body)
      Readable.fromWeb(request.body as NodeWeb<Uint8Array>)
        .on("error", (error) => going.destroy(error))
        .pipe(going)
    else going.end()
  })
}

/** Copies what the engine at `address` serves for `named` to `file`, whole
 * or not at all. Fails for a link that has ended or broke, leaving `file`
 * as it was. */
export async function copyTo(
  named: Named,
  address: string,
  file: string
): Promise<void> {
  const to = relayedTo(named, address)
  const answer = await ask(to, new Request(to))
  if (!answer.ok || !answer.body) {
    // Unread, its connection would stay open.
    await answer.body?.cancel()
    throw new Error("that file's link has ended")
  }
  await writeWholeFrom(file, Readable.fromWeb(answer.body as NodeWeb))
}

/**
 * The answer to `request`, to `app://files`, `app://preview` or
 * `app://upload`: the engine's that gave its token, relayed, wherever
 * `addressOf` says it listens now, so a link goes on working when ssh
 * comes back on a new port. A URL that names no token is refused here,
 * and never asked; a method its host does not take too (`HOSTS`).
 * While `addressOf` waits, as for an engine between runs or a machine
 * that is away, the request waits, and goes once there is an address:
 * Electron does not tell a handler that the page gave up, so one given up
 * goes too, and its answer goes unread. One `addressOf` fails for, and an engine that refuses the connection, give
 * 502, which the page takes for a URL that broke. Main puts no time limit
 * on an answer, since a video's flows as long as it plays.
 */
export const relay = <E, R>(
  request: Request,
  addressOf: (
    machine: string | null
  ) => Effect.Effect<Pick<Address, "url">, E, R>
) =>
  Effect.gen(function* () {
    const named = namedBy(request.url)
    if (!named) return missing()
    if (!HOSTS[new URL(request.url).host]?.methods.includes(request.method))
      return new Response(null, { status: 405 })
    return yield* addressOf(named.machine).pipe(
      Effect.flatMap((address) =>
        Effect.tryPromise(() => ask(relayedTo(named, address.url), request))
      ),
      Effect.catch(() =>
        Effect.succeed(
          new Response("The engine did not answer", { status: 502 })
        )
      )
    )
  })
