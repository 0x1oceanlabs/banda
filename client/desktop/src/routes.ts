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
 * has it (#3045). The window starts no ssh for either. What is left here
 * of ssh is what the Person's gestures in Settings ask of a machine: Test,
 * Install and Stop Banda.
 *
 * The page gets the door's address, the device it is there and the host
 * key that door must prove; main signs the page's hello to that door with
 * this device's key (`signed`). The page holds no secret of that machine's
 * owner, and main reads none. Neither the road (road.ts) nor main's own
 * engine client nor the problems ever reach these engines, so what one of
 * them asks of a window stays on its machine.
 *
 * What the other machine says is not trusted: each line it prints is
 * read only up to 4 KiB, its stderr is logged cut short, a few lines a
 * minute, and the page gets only Banda's own words, and Tailscale's
 * sign-in link once checked. Those words name no machine: the page puts
 * the machine's own name before them (ADR 0095, decision 2). Test's are
 * the one exception: the system the machine runs, and its own name and
 * icon, as its `banda status` says them, cleaned as the page cleans a
 * Welcome's (decision 2). An engine
 * that stops there as asked leaves this Banda running, and is started
 * again only when the page asks, or as this Banda starts again; so is one
 * Stop Banda stopped, whether the host was live then or not. The engine
 * there runs on as Banda quits here, as that machine's service.
 */
import { readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { type MachineIcon, type Named, unspoken } from "@banda/contract"
import type { DialledTeam, Held, Machine, Was } from "@banda/contract/network"
import { Refused, writeWhole } from "@banda/desktop-kit"
import {
  doorParts,
  type EngineAt,
  type HostEntry,
  type HostState,
  type HostTest,
} from "@banda/core"
import type { ToBring } from "./by-ssh"
import type { DialAnswer } from "./engine"
import {
  Clock,
  Console,
  Deferred,
  Effect,
  Option,
  Schema,
  Stream,
} from "effect"
import { ChildProcess, ChildProcessSpawner } from "effect/process"
import { channel } from "./channel"
import { command } from "./child"
import { SAID } from "./program"
import {
  commandArgs,
  failedIn,
  forwardsWhy,
  installCommand,
  installedIn,
  installFor,
  linesOf,
  NOT_FOUND,
  plain,
  probeCommand,
  signInOf,
  stopCommand,
} from "./ssh"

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
/** As the engine says it of a row it brings (`brings` in bringing.rs). */
const ANOTHERS_KEY = "it says the host key that another machine proved"

/** What this machine's engine is to hold of `host`, as this device keeps
 * it there: the door to hold it by, or why there is none. One the engine
 * handed is its own word, and is not handed back: a road that machine
 * says, itself or in the network's log, would stand as handed once it
 * says another. One main keeps is handed to the engine first, with the
 * roads main keeps of it, a machine of this machine's network too: one an
 * engine from before joined keeps no road there of its own, and the road
 * handed stands (#3045; 4c takes main's `host-doors.json` out). One the
 * engine would not take stays on the roads it had, and says why: refused
 * where the network removed it for good, else away for now. */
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
    if (!(yield* provedBy(host, kept.hostKey, run)))
      return refused(ANOTHERS_KEY)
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
          Effect.as(
            no.code === "revoked" ? refused(no.message) : away(no.message)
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

/** What `banda` prints as it refuses (engine/src/main.rs). */
const Refusal = Schema.fromJsonString(
  Schema.Struct({
    error: Schema.Struct({ code: Schema.String, message: Schema.String }),
  })
)
/** What `banda status` prints there, and `banda start`: whether its
 * engine runs, and what it says of itself; and the system the machine
 * runs, and its own name and icon, which are read by hand (`namedOf`), so
 * a bad one leaves the rest (engine/src/status.rs). */
const Status = Schema.fromJsonString(
  Schema.Struct({
    running: Schema.Boolean,
    protocol: Schema.optional(Schema.Number),
    protocols: Schema.optional(
      Schema.Struct({ min: Schema.Number, max: Schema.Number })
    ),
    build: Schema.optional(Schema.String),
    version: Schema.optional(Schema.String),
    system: Schema.optional(Schema.Unknown),
    named: Schema.optional(Schema.Unknown),
  })
)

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

/** The ten icons a machine takes (ADR 0095, decision 1). */
const ICONS: Record<MachineIcon, true> = {
  laptop: true,
  desktop: true,
  tower: true,
  server: true,
  database: true,
  storage: true,
  router: true,
  vm: true,
  phone: true,
  tablet: true,
}

/** A machine's name and icon as its `banda status` says them, cleaned as
 * the page cleans a Welcome's (ADR 0095, decision 2): the name cut at 16
 * characters, an icon not of the ten as `desktop`; none with no name. */
function namedOf(said: unknown): Named | null {
  if (typeof said !== "object" || said === null) return null
  const { name, icon } = said as Record<string, unknown>
  const named = cleaned(name, 16)
  if (!named) return null
  return {
    name: named,
    icon:
      typeof icon === "string" && Object.hasOwn(ICONS, icon)
        ? (icon as MachineIcon)
        : "desktop",
  }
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

type Build = ReturnType<typeof ownOf>

/** What Test found, from the `lines` its probe printed there
 * (`probeCommand`) and the `code` it ended with: the system the machine
 * runs and its own name and icon, as `banda status` says them, else what
 * `uname` says it is; its banda's build as `--version`'s first line says it; and its
 * engine while one runs, as `banda status` says. `own` is this window's
 * build. */
export function foundIn(
  lines: readonly string[],
  code: number,
  own: Build
): HostTest {
  // `banda --version` will say the contracts' numbers on the lines after
  // its first (ADR 0092, decision 6), so `banda status` is the last line.
  const [system, version = ""] = lines
  const status = lines.length > 2 ? lines.at(-1)! : ""
  if (!SAID.test(version)) return { state: "away", why: UNEXPECTED }
  const running = Schema.decodeUnknownOption(Status)(status)
  if (code !== 0 || Option.isNone(running))
    return {
      state: "refused",
      why: `banda there could not say whether its engine runs (code ${code})`,
    }
  const engine = running.value
  return {
    state: "found",
    system:
      cleaned(engine.system, 40) ??
      (system === "Linux" ? "Linux" : system === "Darwin" ? "macOS" : null),
    named: namedOf(engine.named),
    banda: ownOf(version),
    own,
    engine: engine.running
      ? {
          build: buildOf(engine.build),
          version: versionNamed(engine.version),
          speaks: unspoken(engine) === null,
        }
      : null,
  }
}

/** How long Stop Banda waits for the engine there to stop: as long as
 * `banda stop` waits, and the link. */
const STOP_WAIT = 60_000

/** How long each wait is, in ms. */
export type Times = {
  /** After the engine ended its hold of a host, before it is asked again. */
  first: number
  /** After the host was refused, before it is tried again. */
  refused: number
  /** For a machine joined to show, as this machine's engine says it. */
  answer: number
  /** For Test to answer. */
  test: number
}

/** How long a window waits, where a test says nothing else. */
export const TIMES: Times = {
  first: 2_000,
  refused: 10 * 60_000,
  answer: 60_000,
  test: 30_000,
}

/** How many lines from ssh the log takes from a host in a minute. */
const LINES_A_MINUTE = 20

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
  readonly spawner: ChildProcessSpawner.ChildProcessSpawner["Service"]
  readonly env: Record<string, string> | undefined
  readonly times: Times
  readonly own: Effect.Effect<{ build: string | null; version: string | null }>
  /** This build's `install.sh`, read once; none where it carries none. */
  readonly install: Effect.Effect<string | undefined>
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
            link = refused(ANOTHERS_KEY)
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
      // Another machine's key is let go of, and it is asked again later.
      const mine = () => !("why" in link && link.why === ANOTHERS_KEY)
      const pressed = Effect.as(Deferred.await(next), true)
      asked =
        hears !== undefined &&
        (yield* Effect.raceFirst(
          Effect.as(
            Stream.runForEachWhile(hears, (held) =>
              Effect.map(says(held), mine)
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

/** Banda's words for a line from banda there that is not Banda's. */
const UNEXPECTED = "banda there said something unexpected"

/** Why `host` has no banda there to run. */
const notFound = (host: Entry) =>
  host.banda === undefined
    ? `no ${channel.name} found there; set banda in hosts.toml`
    : `no ${host.banda} there; check banda in hosts.toml`

/** Why `host` is away, from the code its ssh ended with, should ssh
 * itself have ended it: a signal, or its own failure, 255. */
const sshEnded = (host: Entry, code: number) =>
  code === KILLED
    ? `ssh to ${host.ssh} was killed`
    : code === 255
      ? `ssh could not reach ${host.ssh}`
      : undefined

/** banda's refusal there, as the page may say it: its code, when plain. */
const refusedWords = (code: string) =>
  `banda there refused (${/^[a-z_]{1,32}$/.test(code) ? code : "?"})`

/** How many lines of what a command there prints are kept. */
const LINES_KEPT = 8

/** What came of a command run there over ssh: the lines it printed, up
 * to `LINES_KEPT`, and the code it ended with; Tailscale's sign-in link,
 * as ssh waits for the Person before it is in; or `late`. */
type Ran =
  { lines: string[]; errors: string[]; code: number } | { url: string } | "late"

/** Runs `remote` on `host` over ssh, for at most `wait` ms (`Ran`). Its
 * stderr is logged, and its last lines kept; `told` hears each line of its stdout as it comes. */
const overSsh = (
  host: Entry,
  remote: string,
  run: Run,
  wait: number,
  told: (line: string) => void = () => {}
) =>
  Effect.scoped(
    Effect.gen(function* () {
      const said = heard(host.name)
      const child = yield* run.spawner.spawn(
        command("ssh", commandArgs(host, remote), run.env, "pipe")
      )
      const lines: string[] = []
      const errors: string[] = []
      const signin = yield* Deferred.make<string>()
      yield* Effect.forkScoped(
        linesOf(child.stderr).pipe(
          Stream.runForEach((line) => {
            // Once it printed, ssh is in: a link is the other machine's.
            const url = lines.length === 0 ? signInOf(line) : undefined
            errors.push(line)
            if (errors.length > LINES_KEPT) errors.shift()
            return (url ? Deferred.succeed(signin, url) : Effect.void).pipe(
              Effect.andThen(said(line))
            )
          }),
          Effect.ignore
        )
      )
      const ended = Effect.all(
        [
          linesOf(child.stdout).pipe(
            Stream.runForEach((line) =>
              Effect.sync(() => {
                if (lines.length < LINES_KEPT) lines.push(line)
                told(line)
              })
            )
          ),
          exited(child),
        ],
        { concurrency: 2 }
      )
      return yield* Effect.raceAll([
        Effect.map(ended, ([, code]): Ran => ({ lines, errors, code })),
        Effect.map(Deferred.await(signin), (url): Ran => ({ url })),
        Effect.as(Effect.sleep(wait), "late" as Ran),
      ])
    })
  )

/** Test: what is at `host`'s address, as `probeCommand` asks there,
 * starting nothing (#837). */
export const probe = (host: Entry, run: Run): Effect.Effect<HostTest> =>
  Effect.gen(function* () {
    const config = yield* configOf(host, run).pipe(Effect.result)
    if (config._tag === "Failure")
      return { state: "refused", why: config.failure } as const
    const forwards = forwardsWhy(host, config.success)
    if (forwards) return { state: "refused", why: forwards } as const
    const ran = yield* overSsh(
      host,
      probeCommand(host.banda),
      run,
      run.times.test
    )
    if (ran === "late")
      return {
        state: "away",
        why: `${host.ssh} did not answer in time`,
      } as const
    if ("url" in ran) return { state: "signin", url: ran.url } as const
    const ssh = sshEnded(host, ran.code)
    if (ssh) return { state: "away", why: ssh } as const
    if (ran.code === NOT_FOUND) return yield* missing(host, run)
    return foundIn(ran.lines, ran.code, yield* run.own)
  }).pipe(
    Effect.catch((error: { message: string }) =>
      Console.error(`banda: Test ${host.ssh}: ${error.message}`).pipe(
        Effect.as<HostTest>({ state: "away", why: "ssh did not start" })
      )
    )
  )

/** A machine where Test found no Banda of this build: what Install would
 * put there, as `install.sh --check` says it there (ADR 0119, decision
 * 8), when this window can install its own version; else why not. A host
 * whose `banda` names one is refused as before: the Person said where. */
const missing = (host: Entry, run: Run) =>
  Effect.gen(function* () {
    const refused = { state: "refused", why: notFound(host) } as const
    const script = yield* run.install
    const { version } = yield* run.own
    if (host.banda !== undefined || script === undefined || version === null)
      return refused
    const ran = yield* overSsh(
      host,
      installCommand(script, [...installFor(), "--check", version]),
      run,
      run.times.test
    )
    if (ran === "late" || "url" in ran) return refused
    const found = installedIn(ran.lines)
    if (ran.code !== 0 || !found.machine)
      return {
        state: "refused",
        why: failedIn(ran.errors) ?? notFound(host),
      } as const
    return {
      state: "missing",
      system: cleaned(found.machine.system, 40),
      arch: found.machine.arch,
      version,
    } as const
  })

/** Install: this build's engine put on `host` by `install.sh` there, each
 * line it says handed to `told` as it comes; the version in place, or why
 * not. */
export const installThere = (
  host: Entry,
  run: Run,
  told: (line: string) => void
) =>
  Effect.gen(function* () {
    const refuse = (message: string) => Effect.fail(new Refused({ message }))
    const script = yield* run.install
    const { version } = yield* run.own
    if (script === undefined)
      return yield* refuse("this Banda carries no install.sh")
    if (version === null)
      return yield* refuse("this Banda says no version to install")
    const ran = yield* overSsh(
      host,
      installCommand(script, [...installFor(), version]),
      run,
      INSTALL_WAIT,
      told
    ).pipe(
      Effect.mapError(
        (error: { message: string }) =>
          new Refused({ message: `ssh did not start: ${error.message}` })
      )
    )
    if (ran === "late")
      return yield* refuse(`${host.ssh} did not finish in time`)
    if ("url" in ran)
      return yield* refuse(`sign in to Tailscale to reach ${host.ssh} first`)
    const done = installedIn(ran.lines).installed
    if (ran.code === 0 && done) return done
    return yield* refuse(
      sshEnded(host, ran.code) ??
        failedIn(ran.errors) ??
        `install.sh there ended with code ${ran.code}`
    )
  })

/** How long Install has there: a download of some 50 MB, over a slow
 * link too. */
const INSTALL_WAIT = 10 * 60_000

/** Stop Banda on `host`: its own `banda stop` there (`stopCommand`). */
export const stopThere = (host: Entry, force: boolean, run: Run) =>
  Effect.gen(function* () {
    const ran = yield* overSsh(
      host,
      stopCommand(host.banda, force),
      run,
      STOP_WAIT
    ).pipe(
      Effect.mapError(
        (error: { message: string }) =>
          new Refused({ message: `ssh did not start: ${error.message}` })
      )
    )
    const refuse = (message: string) => Effect.fail(new Refused({ message }))
    if (ran === "late") return yield* refuse("Banda there did not stop in time")
    if ("url" in ran)
      return yield* refuse(`sign in to Tailscale to reach ${host.ssh} first`)
    if (ran.code === 0) return "stopped" as const
    const refusal =
      ran.code === 1
        ? Option.getOrUndefined(
            Schema.decodeUnknownOption(Refusal)(ran.lines[0] ?? "")
          )
        : undefined
    if (refusal) {
      yield* Console.error(
        `banda: ${host.name}'s banda refused to stop: ${plain(refusal.error.message)}`
      )
      if (refusal.error.code === "conflict" && !force) return "working" as const
      return yield* refuse(refusedWords(refusal.error.code))
    }
    return yield* refuse(
      sshEnded(host, ran.code) ??
        (ran.code === NOT_FOUND
          ? notFound(host)
          : `Banda there did not stop (code ${ran.code})`)
    )
  })

/** The code of a child a signal ended. */
const KILLED = -1

/** The code `child` exited with, or `KILLED`. */
const exited = (child: ChildProcessSpawner.ChildProcessHandle) =>
  child.exitCode.pipe(
    Effect.map(Number),
    Effect.orElseSucceed(() => KILLED)
  )

/** What `program args…` prints, and the code it ends with. */
const outputOf = (run: Run, program: string, args: string[]) =>
  Effect.scoped(
    Effect.gen(function* () {
      const child = yield* run.spawner.spawn(
        ChildProcess.make(program, args, {
          env: run.env,
          extendEnv: true,
          stdin: "ignore",
          stdout: "pipe",
          stderr: "ignore",
          windowsHide: true,
        })
      )
      return yield* Effect.all(
        [child.stdout.pipe(Stream.decodeText, Stream.mkString), exited(child)],
        { concurrency: 2 }
      )
    })
  )

/** What `ssh -G` says of `host`: its config, as the forward will read it;
 * fails with why when it cannot say. */
const configOf = (host: Entry, run: Run) =>
  outputOf(run, "ssh", ["-G", "--", host.ssh]).pipe(
    Effect.flatMap(([said, code]) =>
      code === 0
        ? Effect.succeed(said)
        : Effect.fail(`ssh -G ended with code ${code}`)
    ),
    Effect.timeoutOrElse({
      duration: "10 seconds",
      orElse: () => Effect.fail("ssh -G did not end"),
    }),
    Effect.catchTag("PlatformError", (error) =>
      Effect.fail(`ssh -G did not run: ${error.message}`)
    )
  )

/** Logs what ssh said for host `name`, as `plain` takes it, at most
 * `LINES_A_MINUTE` lines a minute. */
function heard(name: string) {
  let since = Number.NEGATIVE_INFINITY
  let count = 0
  return (line: string) =>
    Effect.gen(function* () {
      const now = yield* Clock.currentTimeMillis
      if (now - since >= 60_000) {
        since = now
        count = 0
      }
      count += 1
      if (count > LINES_A_MINUTE) {
        if (count === LINES_A_MINUTE + 1)
          yield* Console.error(
            `banda: ${name}: ssh says more; the log takes it again in a minute`
          )
        return
      }
      const text = plain(line)
      if (text) yield* Console.error(`banda: ${name}: ssh said: ${text}`)
    })
}
