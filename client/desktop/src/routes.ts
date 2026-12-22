/**
 * The roads to another machine's engine (ADR 0081, decision 4; ADR 0164,
 * decision 8): for each host hosts.ts keeps, what this machine's engine
 * says of it (`keep`): live, away, stopped or refused, and where the page
 * reaches it.
 *
 * Each is reached at its engine's door, as the device this one is there
 * (ADR 0124, decisions 6 and 7), and this machine's engine goes there:
 * one with an ssh address as `network.bring` has it, which starts Banda
 * there, pairs this device by the ssh login and carries the door when
 * nothing else does (#3380); one joined at its door as `network.hold`
 * has it (#3045). The window starts no ssh.
 *
 * The page gets the door's address, the device it is there and the host
 * key that door must prove; main signs the page's hello to that door with
 * this device's key (`signed`). The page holds no secret of that machine's
 * owner, and main reads none. Neither the road (road.ts) nor main's own
 * engine client nor the problems ever reach these engines, so what one of
 * them asks of a window stays on its machine.
 *
 * What the other machine says is not trusted, and the engine cuts and
 * checks it: the page gets only Banda's own words. They name no machine:
 * the page puts the machine's own name before them (ADR 0095, decision
 * 2). An engine that stops there as asked leaves this Banda running, and is started
 * again only when the page asks, or as this Banda starts again; so is one
 * Stop Banda stopped, whether the host was live then or not. The engine
 * there runs on as Banda quits here, as that machine's service.
 */
import { readFileSync } from "node:fs"
import type { Held, Machine, Was } from "@banda/contract/network"
import { Refused, writeWhole } from "@banda/desktop-kit"
import {
  doorParts,
  type EngineAt,
  type HostEntry,
  type HostState,
} from "@banda/core"
import type { ToBring } from "./by-ssh"
import type { DialAnswer, DialBy } from "./engine"
import { Console, Deferred, Effect, Stream } from "effect"
import { SAID } from "./program"

/** One host of `hosts.toml` that ssh reaches: this device's key for it,
 * where ssh goes, and the `banda` it runs there, or none to find this
 * build's own there. The shape stays for `banda --host` (ADR 0081,
 * decision 13). */
export type Entry = HostEntry & { ssh: string }

/** Any host of `hosts.toml`: one ssh reaches, or one joined at its door
 * (ADR 0152, decision 2), which has a `door` and no `ssh`. A machine this
 * device was handed (`Hosts.hand`) is one too, not the file's. Either has
 * `handed` once this machine's engine handed it to this device: what
 * this device is there, the engine's record and no file's. */
export type Listed = HostEntry & { readonly handed?: Door }

/** What a host's proved host key is kept by (`host-keys.json`): its ssh
 * address, its door where it has none, or its name where it has neither,
 * as one joined through its relay. */
export const whereOf = (host: Listed) => host.ssh ?? host.door ?? host.name

/** A relay's address, as `hosts.toml` names it: http or https, a host
 * and a port, no path. */
export const RELAY = /^https?:\/\/[\w.-]+(:\d{1,5})?\/?$/

/** A host's state without its entry, as the page sees it. */
type Without<T> = T extends unknown ? Omit<T, "name" | "ssh" | "banda"> : never
export type Link = Without<HostState>

/** Why a host is not held. */
type Ended = { state: "away" | "refused"; why: string }

const away = (why: string): Ended => ({ state: "away", why })
const refused = (why: string): Ended => ({ state: "refused", why })
/** A host whose key is another's, as `provedBy` judges it here: told by
 * this very value, never by its words. */
const ANOTHERS = refused("it says the host key that another machine proved")
/** Why a row this machine's engine has not handed is away: as Banda
 * starts, and after its engine restarts, until the engine says it. */
export const NOT_FOUND_YET =
  "Banda has not found this machine yet: it tries again in a moment. If it stays so, remove it and add it again."

/** What this machine's engine holds `host` by: what it handed this
 * device, its own record and the only one (#3045, 4c-2b). Not handed
 * yet, as at a start or once the engine started again, one whose host
 * key this device keeps is away until it is; one with none is refused,
 * as nothing brings it back. */
const toHold = (host: Listed, run: Run): Door | Ended =>
  run.key === undefined
    ? refused("a window served for development pairs with no machine")
    : (host.handed ??
      (Object.values(provedKept(run)).includes(whereOf(host))
        ? away(NOT_FOUND_YET)
        : refused(
            "this device keeps no pairing with it: remove it and add it again"
          )))

/** Whether `door` is written as a door's address, by the engine's rule
 * (`doorParts`): https, a name and a port, no path; or this machine's
 * own loopback, as a test's. In small letters, as a door is told from
 * another by how it is written. */
export const isDoor = (door: string): boolean =>
  doorParts(door) !== undefined && door === door.toLowerCase()

/** Text the other machine wrote of itself, as the page may draw it, as
 * the page cleans a Welcome's name (`cleanNamed` in client/ui): no
 * control or format characters (Unicode's Cc and Cf: the bidi controls,
 * zero-width spaces), nor line or paragraph separators, cut at `most`
 * characters, trimmed; none when none is left. */
export const cleaned = (said: unknown, most: number) => {
  if (typeof said !== "string") return null
  const text = [...said.replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/gu, "")]
  return text.slice(0, most).join("").trim() || null
}

/** A build and a version as the page may show them: plain, or none. */
const buildOf = (build: unknown) =>
  typeof build === "string" && /^[0-9a-f]{1,128}$/.test(build) ? build : null
const versionNamed = (version: unknown) =>
  typeof version === "string" &&
  /^[0-9A-Za-z][0-9A-Za-z.+_-]{0,63}$/.test(version)
    ? version
    : null

/** This window's own build, as its `banda --version` says it on its
 * first line (`SAID`). */
export function ownOf(said: string) {
  const [, version, build] = SAID.exec(said) ?? []
  return { build: buildOf(build), version: versionNamed(version) }
}

/** How long each wait is, in ms. */
export type Times = {
  /** After the engine ended its hold of a host, before it is asked again. */
  first: number
  /** After the host was refused, before it is tried again. */
  refused: number
  /** For a machine joined to show, as this machine's engine says it. */
  answer: number
}

/** How long a window waits, where a test says nothing else. */
export const TIMES: Times = {
  first: 2_000,
  refused: 10 * 60_000,
  answer: 60_000,
}

/** How a go tells the host's state: `set` it, or `begin` a go, which
 * `next` ends the wait before, as `link` (connecting, or stopped for the
 * wait before the first go). */
export type Tell = {
  readonly set: (
    link: Link,
    address?: EngineAt,
    revokedBy?: string
  ) => Effect.Effect<void>
  readonly begin: (
    next: Deferred.Deferred<void>,
    link?: Link
  ) => Effect.Effect<void>
}

export type Run = {
  readonly times: Times
  readonly own: Effect.Effect<{ build: string | null; version: string | null }>
  /** This device's key, by which it pairs at another machine's door;
   * with none, none is reached. */
  readonly key: string | undefined
  /** The file of the host keys the machines proved; with none, each is
   * kept for this run of main. */
  readonly proved: string | undefined
  /** The host keys machines said over ssh, by key, each with the address
   * of the machine that said it, for a run with no file (`proved`). */
  readonly provedHere: Record<string, string>
  /** The addresses of the machines of `hosts.toml` now. */
  readonly reached: Effect.Effect<readonly string[]>
  /** The device handed most recently at this same host key, for a
   * hold from before Held.device. A join can change it (#3358). */
  readonly deviceAt: (name: string, hostKey: string) => string | undefined
  /** A host of `hosts.toml` proved `hostKey` anew: a handed machine
   * that is the same goes. */
  readonly claimed: (hostKey: string) => Effect.Effect<void>
  /** The port of this machine's loopback that this machine's engine
   * carries to the door of the machine of `hostKey`, dialled by this
   * device's key through `relay` (`network.dial`), or by the pass of an
   * invitation's secret (`OwnEngine.dial`); none where it has no engine
   * to ask, or the engine would not. */
  readonly dial: (
    hostKey: string,
    relay: string,
    by?: DialBy
  ) => Effect.Effect<DialAnswer | undefined>
  /** Where this machine's engine brings this device at the machine of a
   * row of `hosts.toml`, by ssh too, as that changes
   * (`OwnEngine.bring`). */
  readonly bring: (ask: ToBring) => Stream.Stream<Held>
  /** Where this machine's engine holds this device at the machine of
   * `hostKey`, as that changes (`OwnEngine.hold`). */
  readonly hold: (hostKey: string) => Stream.Stream<Held>
  /** The engine goes to the machine of `hostKey` again now, as the
   * Person asks, past any wait or refusal (`OwnEngine.again`). */
  readonly again: (hostKey: string) => Effect.Effect<void>
  /** What this device is at `host`'s machine, for this machine's engine
   * to bring it by ssh as (`wasOf` in doors-moved.ts). */
  readonly was: (host: Listed) => Effect.Effect<Was | undefined>
  /** Hands this device `machine` on this machine's engine
   * (`OwnEngine.hand`), which keeps it from then on. */
  readonly hand: (machine: Machine) => Effect.Effect<void, Refused>
}

/** The page's word of a road the engine went by. */
const ROUTES = { door: "tailnet", relay: "relay" } as const
const BY_ROUTE = {
  tailnet: "at its door on the tailnet",
  relay: "through its relay",
  ssh: "by ssh",
} as const

/** What the log says of a host whose engine stopped there as asked. */
const stoppedWords = ({ name }: Listed) =>
  `banda: ${name}'s engine stopped as asked; Banda starts it again when asked`

/**
 * Keeps `host` reached for good, as this machine's engine says where it
 * stands: one with an ssh address as the engine brings it
 * (`network.bring`; #3380), with ssh its last road, and one joined at its
 * door as the engine holds it there (`network.hold`; #3045). Live, away,
 * stopped or refused, each is the engine's word, which goes there again
 * by itself; the page's Try again has it go now.
 *
 * An engine that stopped there as asked is started only by ssh, by the
 * first go of a run of this Banda (`start`) and as the page asks, never by
 * itself, as this machine woke. With `held`, it waits for the page before its first go, as Stop
 * Banda stopped it.
 */
export const keep = (
  host: Listed,
  { set, begin }: Tell,
  run: Run,
  /** Set as the page asks for one that stopped there as asked. */
  start: boolean,
  held?: Deferred.Deferred<void>
) =>
  Effect.gen(function* () {
    const { ssh } = host
    const { times } = run
    if (held) {
      yield* Console.error(stoppedWords(host))
      yield* Deferred.await(held)
    }
    /** Whether the page asked for this go: the engine goes past its
     * wait. */
    let asked = false
    while (true) {
      // Made before the go, so it is there as soon as the host shows
      // stopped or refused.
      const next = yield* Deferred.make<void>()
      yield* begin(next)
      const kept = toHold(host, run)
      let link = { state: "connecting" } as Link
      const says = ({ reach, address, why, ...said }: Held) =>
        Effect.gen(function* () {
          const before = link
          // The page comes there as the device the engine went as, which
          // that machine knows it by now, as it joined this network or not
          // (#3352); else as this device keeps it there.
          const hostKey =
            said.host_key ?? ("hostKey" in kept ? kept.hostKey : undefined)
          const device =
            said.device ??
            (hostKey ? run.deviceAt(host.name, hostKey) : undefined)
          // Claimed as soon as it is said: the engine hands the machine to
          // this device before it is live, and it is this row, no other.
          // Nothing of it is kept, and it is not reached, where another
          // machine proved that key to this device: the engine knows only
          // those it brought or was handed itself.
          if (
            ssh !== undefined &&
            said.host_key !== undefined &&
            !(yield* provedBy(host, said.host_key, run))
          ) {
            link = ANOTHERS
            return yield* set(link)
          }
          if (reach.state === "live" && address && hostKey && device) {
            start = false
            const route = reach.ssh ? "ssh" : ROUTES[reach.road]
            // The page hears its build in its engine's own welcome.
            const none = { build: null, version: null }
            link = { state: "live", ...none, own: yield* run.own, route }
            yield* set(link, { url: address, door: { device, hostKey } })
            // The engine says why a road ended again as it is live after:
            // news only where no away was said since.
            const news = before.state === "away" || before.state === "refused"
            return yield* Console.info(
              `banda: ${host.name} is live, ${BY_ROUTE[route]}${why === undefined || news ? "" : `: ${why}`}`
            )
          }
          link = said.sign_in
            ? { state: "signin", url: said.sign_in }
            : said.stopped
              ? { state: "stopped" }
              : reach.state === "away" || reach.state === "refused"
                ? { state: reach.state, why: reach.why }
                : { state: "connecting" }
          const revokedBy =
            reach.state === "refused" &&
            reach.code === "revoked" &&
            link.state === "refused"
              ? hostKey
              : undefined
          yield* set(link, undefined, revokedBy)
          if (link.state === "stopped" && before.state !== "stopped")
            yield* Console.error(stoppedWords(host))
          if (reach.state === "refused" && link.state === "refused")
            yield* Console.error(
              `banda: ${host.name} is refused device=${device ?? "unknown"} code=${reach.code} words=${JSON.stringify(link.why.slice(0, 512))}`
            )
          else if (link.state === "away")
            yield* Console.error(`banda: ${host.name} is away: ${link.why}`)
        })
      const again: Effect.Effect<void> =
        asked && "hostKey" in kept ? run.again(kept.hostKey) : Effect.void
      // ssh may be there before its door and its relay said they are not.
      if (ssh === undefined) yield* again
      const was = ssh === undefined ? undefined : yield* run.was(host)
      const hears: Stream.Stream<Held> | undefined =
        ssh !== undefined
          ? run
              .bring({ name: host.name, start, was })
              .pipe(Stream.mergeEffect(again))
          : "hostKey" in kept
            ? run.hold(kept.hostKey)
            : undefined
      // Refused for another's key as judged here, it is let go of and
      // asked again later; refused by the engine alone, the engine asks
      // it again itself.
      const hearsOn = () => link.state !== "refused" || link !== ANOTHERS
      const pressed = Effect.as(Deferred.await(next), true)
      asked =
        hears !== undefined &&
        (yield* Effect.raceFirst(
          Effect.as(
            Stream.runForEachWhile(hears, (held) =>
              Effect.map(says(held), hearsOn)
            ),
            false
          ),
          pressed
        ))
      if (!asked) {
        // The engine holds it no more, or would not: said as it left it,
        // and held again after a wait, or as the page asks. No address it
        // gave is reached now.
        const left: Link =
          !("hostKey" in kept) && hears === undefined
            ? kept
            : link.state === "away" || link.state === "refused"
              ? link
              : away("this machine's engine holds it no more")
        link = left
        yield* set(left)
        const pause = left.state === "refused" ? times.refused : times.first
        yield* Console.error(
          `banda: ${host.name} is ${left.state}${"why" in left ? ` (${left.why})` : ""}; Banda holds it again in ${pause} ms, or when asked`
        )
        asked = yield* Effect.raceFirst(
          Effect.as(Effect.sleep(pause), false),
          pressed
        )
      }
      if (asked && link.state === "stopped") start = true
    }
  })

/** What this machine's engine handed this device of a machine: the host
 * key it proved, the device this one is there, and its door, where it
 * was handed one. */
export type Door = {
  hostKey: string
  device: string
  door?: string
  relay?: string
}

/** A host key, as an engine says it: an Ed25519 key in base64url. */
export const HOST_KEY = /^[\w-]{43}$/
/** A device's id at a machine, as its engine says it. */
export const DEVICE = /^[\w-]{1,64}$/

/**
 * Whether `host` may be held to `hostKey`, which its engine said over
 * ssh: no other machine of `hosts.toml` said it first. A machine is
 * believed about its own key, as ssh reached it; but this device has one
 * key at every door, so a machine that named another's host key could
 * carry the page's hello on to that door, and be let in there as this
 * device. Each key is kept with the address that said it, in a file, as
 * ssh keeps `known_hosts`, so a machine cannot take another's between
 * runs; one taken out of `hosts.toml` frees its key. A machine refused
 * here is not reached, and the log says so. A machine this device was
 * handed claims no key: its own machine's record says it, and a host of
 * `hosts.toml` that proves the same is that machine (`run.claimed`).
 */
export const provedBy = (host: Listed, hostKey: string, run: Run) =>
  Effect.gen(function* () {
    if (host.handed?.hostKey === hostKey) return true
    const kept = provedKept(run)
    const by = kept[hostKey]
    if (by === whereOf(host)) return true
    if (by !== undefined && (yield* run.reached).includes(by)) {
      yield* Console.error(
        `banda: ${host.name} says the host key that ${by} proved; it is not held to it, and is not reached`
      )
      return false
    }
    kept[hostKey] = whereOf(host)
    yield* keepProved(run, kept)
    yield* run.claimed(hostKey)
    return true
  }).pipe(Effect.orElseSucceed(() => false))

/** Takes back what `provedBy` kept of `hostKey` for `host`, as what it
 * was kept for was not done. */
export const unproved = (host: Listed, hostKey: string, run: Run) =>
  Effect.suspend(() => {
    const kept = provedKept(run)
    if (kept[hostKey] !== whereOf(host)) return Effect.void
    delete kept[hostKey]
    return keepProved(run, kept)
  })

/** Writes the host keys `kept` to `host-keys.json`, whole; with no file,
 * they are this run's own already (`provedKept`). One not written is
 * said, and the run goes on: a go proves it again. */
const keepProved = (run: Run, kept: Record<string, string>) =>
  run.proved === undefined
    ? Effect.void
    : Effect.try(() =>
        writeWhole(run.proved!, `${JSON.stringify(kept, null, 2)}\n`, 0o600)
      ).pipe(
        Effect.catch((error) =>
          Console.error(
            `banda: ${run.proved} cannot be written: ${String(error)}`
          )
        )
      )

/** The host keys kept, each with the address of the machine that said
 * it: `host-keys.json`, or this run's own with no file. One that does not
 * read is none. */
export const provedKept = (run: Run): Record<string, string> => {
  if (run.proved === undefined) return run.provedHere
  try {
    const kept: unknown = JSON.parse(readFileSync(run.proved, "utf8"))
    return typeof kept === "object" && kept !== null
      ? Object.fromEntries(
          Object.entries(kept).filter(
            (one): one is [string, string] => typeof one[1] === "string"
          )
        )
      : {}
  } catch {
    return {}
  }
}

/** The one line a door says of itself at `door`, to a program that asks
 * for no page (`door_says` in the engine), or what answers at its `path`;
 * none where nothing answers `within` ms, or it answers something else.
 * Only its first bytes are read (`LINE_MOST`): it is another machine's
 * word. */
export const lineAt = (door: string, within: number, path = "/") =>
  Effect.tryPromise(async () => {
    const answer = await fetch(new URL(path, door), {
      headers: { accept: "text/plain" },
      redirect: "error",
      signal: AbortSignal.timeout(within),
    })
    const body = answer.ok ? answer.body?.getReader() : undefined
    if (!body) return undefined
    // No more is taken than a line needs, however much it sends.
    const read: Uint8Array[] = []
    for (let size = 0; size < LINE_MOST;) {
      const { done, value } = await body.read()
      if (done) break
      read.push(value)
      size += value.length
    }
    await body.cancel().catch(() => undefined)
    return Buffer.concat(read).subarray(0, LINE_MOST).toString("utf8")
  }).pipe(Effect.orElseSucceed(() => undefined))

/** The most bytes of a door's line that are read: a name of 64
 * characters, a host key and the words between. */
const LINE_MOST = 512
