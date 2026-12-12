/**
 * The roads to another machine's door that need no ssh (ADR 0124,
 * decision 4; ADR 0177, decision 4): its door on the tailnet, and its
 * relay, which this machine's engine dials by its host key. A go asks
 * them (`atDoor`), asks them again beside an ssh that is not in yet
 * (`roadAgain`), and holds the one that answers (`held`), moving between
 * them as they answer. What this device keeps of that door, and whether
 * its host key may be held to, are routes.ts's (`KeptDoor`). Which of the
 * two an address is, it tells by what answers there (`answering`).
 */
import { doorSocket, type EngineAt, type HostState } from "@banda/core"
import { Console, Deferred, Effect } from "effect"
import {
  type Door,
  doorKept,
  doorsKept,
  isDoor,
  lineAt,
  type Listed,
  type Run,
} from "./routes"

/** What this device keeps of a machine's door now, and whether that
 * machine may be held to a host key. */
export type KeptDoor = {
  readonly kept: () => Door | undefined
  /** As `kept`, with the device this window is there now, where the
   * machine's network moved it. */
  readonly followed: Effect.Effect<Door | undefined>
  readonly proved: (hostKey: string) => Effect.Effect<boolean>
}

/** A host's state without its entry, as the page sees it. */
type Without<T> = T extends unknown ? Omit<T, "name" | "ssh" | "banda"> : never
export type Link = Without<HostState>

/** How one go at a host ended, and whether it was live meanwhile. */
export type Ended = (
  | { state: "away"; why: string }
  | { state: "stopped" }
  | { state: "refused"; why: string }
) & { live?: boolean }

export const away = (why: string): Ended => ({ state: "away", why })

/** How the page sees a go's end. */
export const linkOf = (ended: Ended): Link =>
  ended.state === "stopped"
    ? { state: "stopped" }
    : { state: ended.state, why: ended.why }

/** Ends, as away for `why`, once what `answers` asks answered nothing
 * twice in a row, asked every `every` ms. */
export const silent = (
  answers: Effect.Effect<boolean>,
  every: number,
  why: string
) =>
  Effect.gen(function* () {
    for (let missed = 0; missed < 2;) {
      yield* Effect.sleep(every)
      missed = (yield* answers) ? 0 : missed + 1
    }
    return away(why)
  })

/** Whether the door at `url` answers now as the page will ask it: a
 * WebSocket through the same pipe, whose first frame is a door's
 * challenge that says `hostKey`. Its signature is the page's to check,
 * as it holds the door to it; this only says the pipe carries the door. */
export const doorAnswers = (url: string, hostKey: string, within: number) =>
  Effect.callback<boolean>((resume) => {
    let socket: WebSocket | undefined
    const say = (answers: boolean) => {
      clearTimeout(late)
      socket?.close()
      resume(Effect.succeed(answers))
    }
    const late = setTimeout(() => say(false), within)
    try {
      socket = new WebSocket(url)
      socket.onerror = socket.onclose = () => say(false)
      socket.onmessage = ({ data }) => {
        try {
          const frame = JSON.parse(String(data)) as Record<string, unknown>
          say(frame.type === "challenge" && frame.host_key === hostKey)
        } catch {
          say(false)
        }
      }
    } catch {
      say(false)
    }
    return Effect.sync(() => say(false))
  })

/** Why the relay carried nothing: said where it is logged, and on the
 * row of a machine reached at its door alone. */
const RELAY_SILENT =
  "the relay may refuse this device, or the machine is not there"

/** Why a machine reached at its door alone is away. */
export const notAnswered = (host: Listed) =>
  host.relay === undefined
    ? "its door on the tailnet does not answer"
    : `its door does not answer, on the tailnet or through its relay: ${RELAY_SILENT}`

/** Why a machine reached at its door alone is away, whose relay, which
 * this device only learned, refuses it: in the relay's own words. */
const learnedRefuses = (host: Listed, kept: Door, why: string) =>
  `${kept.door === undefined ? "" : `${notAnswered(host)}, and `}the relay it said refuses this device: ${why}`

/** How long the first answer through a relay may take: the engine dials
 * the machine first. */
export const RELAY_WAIT = 15_000

/**
 * A go at `host` at its door with no ssh (ADR 0124, decision 4): by the
 * road that answers first of its door on the tailnet and, with `relay`,
 * the relay its entry names, which this machine's engine dials by host
 * key with this device's key, carrying a port of this loopback to the
 * door (`run.dial`; ADR 0177, decision 4). Live while that door answers,
 * with the page given its address, the device this one is and the host
 * key to hold it to. None where this device keeps no pairing there,
 * another machine holds its key, or no road answers now: ssh goes on.
 * Away, for one with no ssh, where a relay it only learned refuses this
 * device. It starts nothing there, and says the build the last go over
 * ssh said.
 */
export const atDoor = (
  host: Listed,
  set: (link: Link, address?: EngineAt) => Effect.Effect<void>,
  run: Run,
  at: KeptDoor,
  relay = true
): Effect.Effect<Ended | undefined> =>
  Effect.gen(function* () {
    const found = yield* roadAt(host, set, run, at, relay)
    if (found === undefined) return undefined
    // The relay refuses this device: no asking again changes that soon.
    // One it only learned, of a machine reached at its door alone, is
    // away, as with no relay: asked again soon, and its door with it; but
    // its row says it was the relay, in its words (`roadAt` drops one
    // of a machine with ssh, which goes on to ssh).
    if ("refused" in found.road)
      return host.relay === undefined
        ? away(learnedRefuses(host, found.kept, found.road.refused))
        : ({ state: "refused", why: found.road.refused } satisfies Ended)
    return yield* held(host, set, run, at, {
      ...found,
      road: found.road,
      relay,
    })
  })

type Road = { url: string; route: "tailnet" | "relay" }
type Found = { kept: Door; road: Road | { refused: string } }

/** A road to `host`'s door that answers now, with what this device keeps
 * of it there: its door on the tailnet, else, with `relay`, its relay. */
const roadAt = (
  host: Listed,
  set: (link: Link, address?: EngineAt) => Effect.Effect<void>,
  run: Run,
  at: KeptDoor,
  relay: boolean
): Effect.Effect<Found | undefined> =>
  Effect.gen(function* () {
    const kept = yield* at.followed
    if (run.key === undefined || kept === undefined) return undefined
    const { hostKey, device } = kept
    const via = host.relay ?? kept.relay
    if (!(yield* at.proved(hostKey))) return undefined
    const tailnet = kept.door === undefined ? undefined : doorSocket(kept.door)
    const road: Found["road"] | undefined =
      tailnet !== undefined &&
      (yield* doorAnswers(tailnet, hostKey, run.times.door))
        ? { url: tailnet, route: "tailnet" }
        : relay && via !== undefined
          ? yield* throughRelay(host, via, hostKey, device, set, run)
          : undefined
    // A relay it only learned refusing is no road, as with no relay, where
    // ssh goes on: it is asked again soon, and its door with it.
    if (
      road === undefined ||
      ("refused" in road && host.relay === undefined && host.ssh !== undefined)
    )
      return undefined
    return { kept, road }
  })

/** A road to `host`'s door that answers, asked every `times.door` ms
 * until ssh is in (`sshIn`): after that, none. A relay that refuses this
 * device is asked no more, and its words go to `refused`. */
export const roadAgain = (
  host: Listed,
  run: Run,
  at: KeptDoor,
  sshIn: Deferred.Deferred<void>,
  relay: boolean,
  refused: (why: string) => void
) =>
  Effect.gen(function* () {
    while (true) {
      yield* Effect.sleep(run.times.door)
      if (yield* Deferred.isDone(sshIn)) return yield* Effect.never
      // Said by nothing: ssh says how its go goes, as a sign-in link.
      const found = yield* roadAt(host, () => Effect.void, run, at, relay)
      // ssh in while it was asked goes on.
      if (found === undefined || (yield* Deferred.isDone(sshIn))) continue
      if (!("refused" in found.road))
        return { kept: found.kept, road: found.road, relay }
      refused(found.road.refused)
      relay = false
    }
  })

/** Live at `host`'s door by the road found, until it stops answering;
 * through its relay, it moves to its door on the tailnet once that
 * answers, and, with `relay`, back to its relay once the tailnet is
 * silent (#2774). */
export const held = (
  host: Listed,
  set: (link: Link, address?: EngineAt) => Effect.Effect<void>,
  run: Run,
  at: KeptDoor,
  { kept, road, relay }: { kept: Door; road: Road; relay: boolean }
) =>
  Effect.gen(function* () {
    const { hostKey, device, build, version } = kept
    let { url, route } = road
    while (true) {
      const where =
        route === "tailnet" ? "at its door on the tailnet" : "through its relay"
      // Live at its door on the tailnet, as kept now: this machine's
      // engine carries the Person's Quiet there too, as through its relay
      // (#2867, path B). Not waited for.
      const door = at.kept()?.door ?? kept.door
      if (route === "tailnet" && door !== undefined)
        yield* run.teamDoor(hostKey, door, { device, name: host.name })
      yield* set(
        { state: "live", build, version, own: yield* run.own, route },
        { url, door: { device, hostKey } }
      )
      yield* Console.info(`banda: ${host.name} is live, ${where}`)
      const ended = silent(
        doorAnswers(url, hostKey, run.times.door),
        run.times.door,
        `${host.name}'s door stopped answering ${where}`
      )
      // Through its relay, its door on the tailnet is asked too, as kept
      // now (one learned since counts), and the page moves there as soon
      // as it answers.
      const back =
        route === "relay" ? answersAgain(at, hostKey, run) : Effect.never
      const end = yield* Effect.raceFirst(ended, back)
      if (typeof end !== "string") {
        // As kept now: one learned since it went live counts.
        const via = host.relay ?? at.kept()?.relay ?? kept.relay
        const again =
          route === "tailnet" && relay && via !== undefined
            ? yield* throughRelay(host, via, hostKey, device, set, run)
            : undefined
        if (again !== undefined && !("refused" in again)) {
          ;({ url, route } = again)
          continue
        }
        yield* set(linkOf(end))
        return { ...end, live: true } satisfies Ended
      }
      url = end
      route = "tailnet"
    }
  })

/** The door on the tailnet `host` keeps, once it answers with
 * `hostKey`: asked every `times.door` ms. */
const answersAgain = (at: KeptDoor, hostKey: string, run: Run) =>
  Effect.gen(function* () {
    const every = run.times.door
    while (true) {
      yield* Effect.sleep(every)
      const door = at.kept()?.door
      const socket = door === undefined ? undefined : doorSocket(door)
      if (socket && (yield* doorAnswers(socket, hostKey, every))) return socket
    }
  })

/** The door of `host` through `relay`, once it answers there: dialled as
 * the team's machine where this window is `device`, so this machine's
 * engine carries the Person's Quiet there (#2867). */
const throughRelay = (
  host: Listed,
  relay: string,
  hostKey: string,
  device: string,
  set: (link: Link, address?: EngineAt) => Effect.Effect<void>,
  run: Run
) =>
  Effect.gen(function* () {
    yield* set({ state: "connecting" })
    const dialled = yield* run.dial(hostKey, relay, { device, name: host.name })
    if (dialled === undefined || "refused" in dialled) return dialled
    const url = `ws://127.0.0.1:${dialled.port}/ws`
    if (yield* doorAnswers(url, hostKey, RELAY_WAIT))
      return { url, route: "relay" as const }
    yield* Console.error(
      `banda: ${host.name} did not answer through its relay: ${RELAY_SILENT}`
    )
    return undefined
  })

/** Keeps the relay `host`'s machine says (C2), under its name beside its
 * pairing, or forgets it for `""`; none for one reached by ssh, or one
 * that is no relay's address. */
export const relayKept = (host: Listed, relay: string, run: Run) => {
  const was = host.ssh === undefined ? doorKept(host, run) : undefined
  const now = relay || undefined
  // One its hosts.toml names already goes by that.
  if (!was || was.relay === now || host.relay === relay) return
  if (now === undefined || RELAY.test(now))
    doorsKept(run, { [host.name]: { ...was, relay: now } })
}

/** A relay's address, as `hosts.toml` names it: http or https, a host
 * and a port, no path. */
export const RELAY = /^https?:\/\/[\w.-]+(:\d{1,5})?\/?$/

/** A door's line: the name its machine says, and its host key. */
export const BANDA_LINE = /^Banda on (.{1,64}) · ([\w-]{43})\s*$/u

/** What answers at `address` within `within` ms: a door, by the line it
 * says; else, where `relay` asks it, an iroh relay, well at `/healthz`
 * as relay.banda.so is (ADR 0177, decision 5), told by what answers and
 * never by a door's not answering. Both are asked at once. */
export const answering = (address: string, relay: boolean, within: number) =>
  Effect.map(
    Effect.all(
      [
        isDoor(address) ? lineAt(address, within) : Effect.succeed(undefined),
        relay && RELAY.test(address)
          ? lineAt(address, within, "/healthz")
          : Effect.succeed(undefined),
      ],
      { concurrency: "unbounded" }
    ),
    ([line, health]) => ({
      line,
      relayed: !BANDA_LINE.test(line ?? "") && isWell(health),
    })
  )

/** Whether `health` is an iroh relay's word that it is well. */
const isWell = (health: string | undefined) => {
  try {
    return (JSON.parse(health ?? "") as { status?: unknown }).status === "ok"
  } catch {
    return false
  }
}

/** The host of each of `sockets` at another machine's door, with its
 * port where it has one, once, sorted: an engine through this machine's
 * loopback is at none. */
export function doorHosts(sockets: readonly (string | undefined)[]): string[] {
  const hosts = sockets.flatMap((url) =>
    url?.startsWith("wss://") && URL.canParse(url) ? [new URL(url).host] : []
  )
  return [...new Set(hosts)].sort()
}
