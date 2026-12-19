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
import { dirname, join } from "node:path"
import type { DialledTeam, Held, Machine, Was } from "@banda/contract/network"
import { Refused, writeWhole } from "@banda/desktop-kit"
import {
  doorParts,
  type EngineAt,
  type HostEntry,
  type HostState,
} from "@banda/core"
import type { ToBring } from "./by-ssh"
import type { DialAnswer } from "./engine"
import { Console, Deferred, Effect, Stream } from "effect"
import { SAID } from "./program"

/** One host of `hosts.toml` that ssh reaches: this device's key for it,
 * where ssh goes, and the `banda` it runs there, or none to find this
 * build's own there. The shape stays for `banda --host` (ADR 0081,
 * decision 13). */
export type Entry = HostEntry & { ssh: string }

/** Any host of `hosts.toml`: one ssh reaches, or one joined at its door
 * (ADR 0152, decision 2), which has a `door` and no `ssh`. A machine this
 * device was handed (`Hosts.hand`) is one too, not the file's: it has
 * what this device is at its door, in memory alone. */
export type Listed = HostEntry & { readonly handed?: Door }

/** What a host's kept records go by, its host key and its door: its ssh
 * address, or its door where it has none. */
export const whereOf = (host: Listed) => host.ssh ?? host.door ?? host.name

/** What this device keeps of `host`'s door, a row of `hosts.toml`: under
 * what it goes by, or under its door, as it was joined there before it
 * got an ssh address. */
export const doorKept = (host: Listed, run: Run): Door | undefined => {
  const kept = doorsKept(run)
  return (
    kept[whereOf(host)] ??
    (host.door === undefined ? undefined : kept[host.door]) ??
    // One joined through its relay is kept by its name.
    (host.relay === undefined ? undefined : kept[host.name])
  )
}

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

/** What this machine's engine is to hold of `host`, as this device keeps
 * it there: the door to hold it by, or why there is none. One the engine
 * handed is its own word, and is not handed back: a road that machine
 * says, itself or in the network's log, would stand as handed once it
 * says another. One main keeps is handed to the engine first, with the
 * roads main keeps of it, a machine of this machine's network too: one an
 * engine from before joined keeps no road there of its own, and the road
 * handed stands (#3045; 4c takes main's `host-doors.json` out). One the
 * engine would not take stays on the roads it had, and says why: refused
 * where the network removed it for good or it is one past the most, else
 * away for now. */
const toHold = (host: Listed, run: Run): Effect.Effect<Door | Ended> =>
  Effect.gen(function* () {
    if (run.key === undefined)
      return refused("a window served for development pairs with no machine")
    if (host.handed !== undefined) return host.handed
    const kept = doorKept(host, run)
    if (kept === undefined)
      return refused(
        "this device keeps no pairing with it: remove it and add it again"
      )
    // The door its pairing keeps, before the file's.
    const door = kept.door ?? host.door
    const relay = host.relay ?? kept.relay
    if (door === undefined && relay === undefined)
      return away("no road to it is kept here: neither its door nor a relay")
    if (!(yield* provedBy(host, kept.hostKey, run))) return ANOTHERS
    const machine: Machine = {
      name: host.name,
      host_key: kept.hostKey,
      device: kept.device,
      ...(door !== undefined && { door }),
      ...(relay !== undefined && { relay }),
    }
    return yield* run.hand(machine).pipe(
      Effect.as<Door | Ended>(kept),
      Effect.catch((no) =>
        Console.error(
          `banda: this machine's engine does not hold ${host.name}: ${no.message}`
        ).pipe(
          // Removed by the network, or past the most a device is handed
          // (ADR 0152, decision 6): neither passes by itself.
          Effect.as(
            no.code === "revoked" || no.code === "conflict"
              ? refused(no.message)
              : away(no.message)
          )
        )
      )
    )
  })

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
  readonly set: (link: Link, address?: EngineAt) => Effect.Effect<void>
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
  /** A host of `hosts.toml` proved `hostKey` anew: a handed machine
   * that is the same goes. */
  readonly claimed: (hostKey: string) => Effect.Effect<void>
  /** The port of this machine's loopback that this machine's engine
   * carries to the door of the machine of `hostKey`, dialled by this
   * device's key through `relay` (`network.dial`); none where it has no
   * engine to ask, or the engine would not. */
  readonly dial: (
    hostKey: string,
    relay: string,
    team?: DialledTeam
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
  /** Hands this device `machine` on this machine's engine
   * (`OwnEngine.hand`). */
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

/** What this device keeps of `host` from before its engine brought it by
 * ssh, for the engine to keep. */
const wasOf = (host: Listed, run: Run): Was | undefined => {
  const kept = doorKept(host, run) ?? host.handed
  return kept && { host_key: kept.hostKey, device: kept.device }
}

/** Keeps what the engine said of `host` as it brought it by ssh, in
 * place of what main kept: its host key, and the device this one is
 * there. Its roads are the engine's to keep from then on. */
const broughtAs = (ssh: string, hostKey: string, device: string, run: Run) => {
  const was = doorsKept(run)[ssh]
  if (was?.hostKey !== hostKey || was.device !== device || was.door)
    doorsKept(run, { [ssh]: { hostKey, device } })
}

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
      // The roads main still keeps of it go to the engine first.
      const kept = yield* toHold(host, run)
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
            said.device ?? ("hostKey" in kept ? kept.device : undefined)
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
            if (ssh !== undefined) broughtAs(ssh, hostKey, device, run)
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
          yield* set(link)
          if (link.state === "stopped" && before.state !== "stopped")
            yield* Console.error(stoppedWords(host))
          if (link.state === "away" || link.state === "refused")
            yield* Console.error(
              `banda: ${host.name} is ${link.state}: ${link.why}`
            )
        })
      const again: Effect.Effect<void> =
        asked && "hostKey" in kept ? run.again(kept.hostKey) : Effect.void
      // ssh may be there before its door and its relay said they are not.
      if (ssh === undefined) yield* again
      const hears: Stream.Stream<Held> | undefined =
        ssh !== undefined
          ? run
              .bring({ name: host.name, start, was: wasOf(host, run) })
              .pipe(Stream.mergeEffect(again))
          : "hostKey" in kept
            ? run.hold(kept.hostKey)
            : undefined
      // Refused for another's key as judged here, it is let go of and
      // asked again later, with the roads kept of it here; refused by the
      // engine alone, the engine asks it again itself.
      const hearsOn = () =>
        link.state !== "refused" || (link !== ANOTHERS && kept !== ANOTHERS)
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

/** What this device keeps of a machine it paired at, by its address, to
 * reach its door on the tailnet: the host key it proved, the device this
 * one is there, and where its door is served, once it said. */
export type Door = {
  hostKey: string
  device: string
  door?: string
  /** The relay it is reached at by its host key, as a build before #3045
   * PR 5 learned it once joined at its door (ADR 0177, decision 4): its
   * entry's `relay` goes first. Read only, until 4c removes the file: the
   * engine's hold hears that relay itself now. */
  relay?: string
}

/** Those kept for a run of main with no file. */
let doorsHere: Record<string, Door> = {}

/** The doors kept, in `host-doors.json` beside the host keys; with
 * `more`, kept with those too. A file that does not read is none. */
export const doorsKept = (run: Run, more?: Record<string, Door>) => {
  const file =
    run.proved === undefined
      ? undefined
      : join(dirname(run.proved), "host-doors.json")
  let kept = doorsHere
  if (file !== undefined)
    try {
      kept = JSON.parse(readFileSync(file, "utf8")) as Record<string, Door>
    } catch {
      kept = {}
    }
  if (more === undefined) return kept
  kept = { ...kept, ...more }
  doorsHere = kept
  if (file !== undefined)
    try {
      writeWhole(file, `${JSON.stringify(kept, null, 2)}\n`, 0o600)
    } catch {
      // Kept for this run alone.
    }
  return kept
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
const provedBy = (host: Listed, hostKey: string, run: Run) =>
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
    if (run.proved !== undefined)
      writeWhole(run.proved, `${JSON.stringify(kept, null, 2)}\n`, 0o600)
    yield* run.claimed(hostKey)
    return true
  }).pipe(Effect.orElseSucceed(() => false))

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
