/**
 * The roads to another machine's engine (ADR 0081, decision 4; ADR 0164,
 * decision 8): for each host hosts.ts keeps, a go after a go (`keep`),
 * which says it live, away, stopped or refused, and where the page
 * reaches it.
 *
 * Each is reached at its engine's door, as the device this one is there
 * (ADR 0124, decisions 6 and 7); ssh only asks, starts once, pairs and
 * carries the door when nothing else does, each ssh the system's, never
 * through a shell:
 *
 * - one asks how the engine there runs (`banda status`), which starts
 *   nothing. Where none runs and it did not stop as asked, another starts
 *   it (`banda start`), as that machine's service, never as a child of
 *   the link. One that stopped as asked, by Quit Banda or `banda stop`
 *   there, is started only by the first go of a run of this Banda, and
 *   when the page asks;
 * - one pairs this device, by its login (`banda devices add`, the same
 *   device each time), and one asks where the door is served;
 * - the forward carries a port of this machine's loopback to the door's
 *   port on that machine's loopback, while its door on the tailnet does
 *   not answer.
 *
 * The page gets the door's address, the device it is there and the host
 * key that door must prove; main signs the page's hello to that door with
 * this device's key (`signed`). The page holds no secret of that machine's
 * owner, and main reads none: a Banda from before the door is refused,
 * and says to update it. Where this machine's engine holds it, at its
 * door on the tailnet or through its relay (`network.hold`; #3045), no
 * forward runs: the page reaches the door the engine holds, live, away or
 * refused as the engine says, and after a go that was live that hold is
 * heard before any ssh, as when this machine wakes. Through the forward,
 * only once that ssh itself listens on the port, never another program
 * that took it first, and the door answers there with its host key: a
 * live forward is one whose door answers, asked every few seconds, away
 * once it answered nothing twice, or as the forward ends.
 * Neither the road (road.ts) nor main's own engine client nor the
 * problems ever reach these engines, so what one of them asks of a window
 * stays on its machine.
 *
 * What the other machine says is not trusted: each line it prints is
 * read only up to 4 KiB, its stderr is logged cut short, a few lines a
 * minute, and the page gets only the window's own words, and Tailscale's
 * sign-in link once checked. Those words name no machine: the page puts
 * the machine's own name before them (ADR 0095, decision 2). Test's are
 * the one exception: the system the machine runs, and its own name and
 * icon, as its `banda status` says them, cleaned as the page cleans a
 * Welcome's (decision 2). An engine
 * that stops there as asked leaves this Banda running, and is started
 * again only when the page asks, or as this Banda starts again; so is one
 * Stop Banda stopped, whether the host was live then or not. A refused
 * host is tried again every ten minutes, or when the page asks. Quitting
 * Banda ends its ssh; the engine there runs on, as that machine's service.
 */
import { createConnection, createServer, type AddressInfo } from "node:net"
import { readFileSync } from "node:fs"
import { hostname } from "node:os"
import { dirname, join } from "node:path"
import { type MachineIcon, type Named, PROTOCOL } from "@banda/contract"
import type { DialledTeam, Held, Machine } from "@banda/contract/network"
import { Refused, writeWhole } from "@banda/desktop-kit"
import {
  doorParts,
  type EngineAt,
  type HostEntry,
  type HostState,
  type HostTest,
} from "@banda/core"
import { type DialAnswer, REMOVED } from "./engine"
import { ORIGIN } from "./key"
import {
  Clock,
  Console,
  Deferred,
  Effect,
  Fiber,
  Option,
  Queue,
  Schema,
  type Scope,
  Stream,
} from "effect"
import { ChildProcess, ChildProcessSpawner } from "effect/process"
import { channel, CHANNELS } from "./channel"
import { command } from "./child"
import { SAID } from "./program"
import { heldOnLinux, listenersIn } from "./listening"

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

/** What this device keeps of `host`'s door: what it was handed, or what
 * it keeps under what the host goes by, or under its door, as it was
 * joined there before it got an ssh address. */
export const doorKept = (host: Listed, run: Run): Door | undefined => {
  const kept = doorsKept(run)
  const door =
    host.handed ??
    kept[whereOf(host)] ??
    (host.door === undefined ? undefined : kept[host.door]) ??
    // One joined through its relay is kept by its name.
    (host.relay === undefined ? undefined : kept[host.name])
  // The relay one said once joined at its door is kept by its name (C2),
  // laid only over the same machine's pairing.
  const named = kept[host.name]
  return door && named?.relay && !door.relay && named.hostKey === door.hostKey
    ? { ...door, relay: named.relay }
    : door
}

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

/** What this device keeps of `host`'s door now: where its machine is of
 * this machine's network, this window is there the device it is here,
 * as the network moved it when one of them joined the other's (#2804). */
const keptNow = (host: Listed, run: Run) =>
  Effect.gen(function* () {
    const kept = doorKept(host, run)
    if (!kept || host.handed) return kept
    const device = yield* run.device(kept.hostKey)
    if (device === undefined || device === kept.device) return kept
    const where = [whereOf(host), host.door, host.name].find(
      (one) => one !== undefined && doorsKept(run)[one]
    )
    if (where) doorsKept(run, { [where]: { ...kept, device } })
    return { ...kept, device }
  })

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
 * twice in a row, asked every `every` ms: ssh's forward, the road main
 * carries itself. */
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

/** What this machine's engine is to hold of `host`, as this device keeps
 * it there: the door to hold it by, and none where it keeps no road
 * there, another machine proved its host key, or this device has no key.
 * Handed to it first, with the roads main keeps of it, a machine of this
 * machine's network too: one an engine from before joined keeps no road
 * there of its own, and the road handed stands (#3045; 4c takes main's
 * `host-doors.json` out). Refused, in the engine's words, where it would
 * not take it. */
export const toHold = (host: Listed, run: Run) =>
  Effect.gen(function* () {
    const kept = yield* keptNow(host, run)
    // The door it learned last, as `learn` keeps it, before the file's.
    const door = kept?.door ?? host.door
    const relay = host.relay ?? kept?.relay
    if (run.key === undefined || kept === undefined) return undefined
    if (door === undefined && relay === undefined) return undefined
    if (!(yield* provedBy(host, kept.hostKey, run))) return undefined
    const machine: Machine = {
      name: host.name,
      host_key: kept.hostKey,
      device: kept.device,
      ...(door !== undefined && { door }),
      ...(relay !== undefined && { relay }),
    }
    // One the engine would not take stays on the roads it had, and says
    // why: refused only where the network removed it for good, else away
    // for now.
    return yield* run.hand(machine).pipe(
      Effect.as(kept),
      Effect.catch((refused) =>
        Console.error(
          `banda: this machine's engine does not hold ${host.name}: ${refused.message}`
        ).pipe(
          Effect.as<{ refused: string } | { away: string }>(
            refused.message === REMOVED
              ? { refused: refused.message }
              : { away: refused.message }
          )
        )
      )
    )
  })

/** Hears the engine's hold of `hostKey` (`Run.hold`) one `Held` at a
 * time, none once the engine ended it, while the scope lasts or until
 * `stop`. */
const hearHold = (run: Run, hostKey: string) =>
  Effect.gen(function* () {
    const heard = yield* Queue.unbounded<Held | undefined>()
    const hearing = yield* Effect.forkScoped(
      run.hold(hostKey).pipe(
        Stream.runForEach((held) => Queue.offer(heard, held)),
        Effect.andThen(Queue.offer(heard, undefined))
      )
    )
    return { next: Queue.take(heard), stop: Fiber.interrupt(hearing) }
  })
type Hearing = Effect.Success<ReturnType<typeof hearHold>>

/** The first word of `hearing` past its going: where the engine's go
 * left the device; none where the engine ended the hold. */
const firstWord = (hearing: Hearing) =>
  Effect.gen(function* () {
    while (true) {
      const held = yield* hearing.next
      if (held?.reach.state !== "connecting") return held
    }
  })

/** The first word of `hearing` within `ms`; none past it. */
const wordWithin = (hearing: Hearing, ms: number) =>
  Effect.map(
    Effect.timeoutOption(firstWord(hearing), ms),
    Option.getOrUndefined
  )

/** The first live of `hearing` before ssh is in (`inBy`); once ssh is
 * in, the hold is let go of, and none comes. */
const liveBefore = (hearing: Hearing, inBy: Deferred.Deferred<void>) =>
  Effect.gen(function* () {
    while (true) {
      const held = yield* Effect.raceFirst(
        hearing.next,
        Effect.as(Deferred.await(inBy), "in" as const)
      )
      if (held === "in") yield* hearing.stop
      if (held === "in" || held === undefined) return yield* Effect.never
      if (held.reach.state === "live" && held.address !== undefined) return held
    }
  })

/** Says each `Held` of `hearing` to the page, `first` first, as `kept`
 * pairs this device there: live with where the page opens its session,
 * else the engine's state and its why. Until the engine ends the hold;
 * `whileLive`, until it was live and is no more, as ssh goes on then.
 * How it ended, and whether it was live meanwhile. */
const follow = (
  host: Listed,
  set: (link: Link, address?: EngineAt) => Effect.Effect<void>,
  run: Run,
  kept: Door,
  hearing: Hearing,
  whileLive: boolean,
  first?: Held
) =>
  Effect.gen(function* () {
    const own = yield* run.own
    let live = false
    let ended = away("this machine's engine holds it no more")
    // The engine says why a road ended again as it is live after: news
    // only where no away was said since.
    let said = false
    let held = first ?? (yield* hearing.next)
    for (; held !== undefined; held = yield* hearing.next) {
      const { reach, address, why } = held
      if (reach.state === "live" && address !== undefined) {
        live = true
        const route = reach.road === "door" ? "tailnet" : "relay"
        const { build, version, device, hostKey } = kept
        yield* set(
          { state: "live", build, version, own, route },
          { url: address, door: { device, hostKey } }
        )
        yield* Console.info(
          `banda: ${host.name} is live, ${route === "tailnet" ? "at its door on the tailnet" : "through its relay"}${why === undefined || said ? "" : `: ${why}`}`
        )
        said = false
        continue
      }
      if (reach.state !== "away" && reach.state !== "refused") {
        yield* set({ state: "connecting" })
        continue
      }
      ended = { state: reach.state, why: reach.why }
      said = true
      yield* set(linkOf(ended))
      yield* Console.error(
        `banda: ${host.name} is ${reach.state}: ${reach.why}`
      )
      if (live && whileLive) break
    }
    // The engine ended its hold with no word of where: the page reaches
    // that address no more.
    if (held === undefined) yield* set(linkOf(ended))
    return { ...ended, live }
  })

/** Whether `door` is written as a door's address, by the engine's rule
 * (`doorParts`): https, a name and a port, no path; or this machine's
 * own loopback, as a test's. In small letters, as a door is told from
 * another by how it is written. */
export const isDoor = (door: string): boolean =>
  doorParts(door) !== undefined && door === door.toLowerCase()

/** What every ssh is given: no terminal, no agent, no X11, no tunnel, no
 * command of the config's own, no connection shared with another ssh, no
 * question asked, the log level that shows Tailscale's sign-in link, and
 * a machine that does not answer in 10 s given up, so one asleep shows
 * away soon (#824). */
const PLAIN_SSH = [
  "-T",
  "-a",
  "-x",
  "-o",
  "BatchMode=yes",
  "-o",
  "RemoteCommand=none",
  "-o",
  "Tunnel=no",
  "-o",
  "LogLevel=INFO",
  "-o",
  "ForwardAgent=no",
  "-o",
  "ForwardX11=no",
  "-o",
  "ConnectTimeout=10",
  "-o",
  "ControlPath=none",
  "-o",
  "ControlMaster=no",
]

/** What an ssh that may wait for Tailscale's sign-in is given, the
 * one that asks or starts, Test's and Stop Banda's: it asks the machine every 15 s
 * whether it is there, which keeps the link open through a router, and
 * gives up after about 12 minutes of silence. Before it is in, ssh waits
 * that long for each answer too (OpenSSH), and Tailscale SSH says nothing
 * while the Person signs in, so it is longer than they are given
 * (`TIMES.signin`): the window's own waits say when it is late, and the
 * forward when a live link is gone. */
const PATIENT = ["-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=48"]

/** What the forward is given: it asks every 5 s and gives up after 3
 * asks with no answer, so a machine asleep while live shows away in
 * about 20 s, not 45 (#824). Before it is in, it waits 15 s for each
 * answer, which is enough: it starts once ssh was in, past any
 * sign-in. */
const QUICK = ["-o", "ServerAliveInterval=5", "-o", "ServerAliveCountMax=3"]

/** What a shell exits with when it finds no program to run. */
const NOT_FOUND = 127
/** What `banda` exits with when it could not do its part (engine/src/
 * main.rs): `banda start` where it could start no engine, as on a Mac
 * with nobody logged in at its screen. The window tries again as after
 * any end. */
const BROKEN = 2

/** This build's names, which are looked for there: its program
 * on PATH and its data folder (`banda-dev`), and its app (`Banda Dev`). */
type Own = { readonly folder: string; readonly name: string }

/** The session's runtime folder, when ssh set none, so systemd's user
 * manager answers there. */
const RUNTIME = `env XDG_RUNTIME_DIR="\${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"`

/** What runs `banda` there through `sh`, whatever the login shell is:
 * the lines `run` makes of the `banda` it is given. `banda` is plain
 * (`BANDA`), so it goes in as it is, and `~/` is home there. With no
 * `banda`, it runs the first of this build's own it finds: on PATH, the
 * newest copy the window there keeps in its data folder (program.ts,
 * channel.ts), as that machine's `uname` says where that is, or macOS's
 * app; with none, it says which other Banda is there (`others`) and
 * exits 127. `own`'s names are channel.ts's, in letters, digits, spaces
 * and -. */
const throughSh = (
  banda: string | undefined,
  own: Own,
  run: (banda: string) => string[]
) => {
  const lines =
    banda !== undefined
      ? run(banda)
      : [
          `case $(uname) in Darwin) d="$HOME/Library/Application Support" ;; *) d="\${XDG_DATA_HOME:-$HOME/.local/share}" ;; esac`,
          `b=$(command -v ${own.folder}) || b=$(ls -1d "$d"/${own.folder}/engine/*/banda 2>/dev/null | sort -V | tail -n 1)`,
          `[ -x "$b" ] || b="/Applications/${own.name}.app/Contents/Resources/banda"`,
          `[ -x "$b" ] || { echo "no ${own.name} here" >&2; ${others(own)}exit ${NOT_FOUND}; }`,
          ...run(`"$b"`),
        ]
  return `sh -c '${lines.join("; ")}'`
}

/** What says, where none of `own` was found there, each other Banda that
 * is: its name and where, for the Person to name in `banda` if that is
 * the one they mean. None is run in its place: each Banda keeps its own
 * engine and Projects (ADR 0141), so which one a host means is the
 * Person's to say. */
const others = (own: Own) =>
  Object.values(CHANNELS)
    .filter((other) => other.folder !== own.folder)
    .map(
      ({ folder, name }) =>
        `o=$(command -v ${folder}) || o=$(ls -1d "$d"/${folder}/engine/*/banda 2>/dev/null | sort -V | tail -n 1); [ -x "$o" ] && echo "${name} is there: $o" >&2; `
    )
    .join("")

/** What starts that machine's engine (`throughSh`): `banda start`, which
 * starts it as that machine's service when none answers, never as a
 * child of the link, and says how it runs, as `banda status` does. */
export const startCommand = (banda: string | undefined, own: Own = channel) =>
  throughSh(banda, own, (b) => [`exec ${RUNTIME} BANDA_OVER_SSH=1 ${b} start`])

/** What asks that machine how its engine runs (`throughSh`): `banda
 * status`, which starts nothing. */
export const statusCommand = (banda: string | undefined, own: Own = channel) =>
  throughSh(banda, own, (b) => [`exec ${RUNTIME} ${b} status`])

/** What pairs this device there (`throughSh`), by its ssh login, which
 * gives what the login already gives (ADR 0124, decision 6): `banda
 * devices add`, with this device's `key` and `name`, from the origin of
 * Banda's page. The same device each time. `name` goes in double quotes
 * inside `sh -c '…'`, so it keeps only what needs no escape there. */
export const pairCommand = (
  banda: string | undefined,
  key: string,
  name: string,
  own: Own = channel
) =>
  throughSh(banda, own, (b) => [
    `exec ${RUNTIME} ${b} devices add --key ${key} --name "${nameThere(name)}" --kind desktop --origin ${ORIGIN}`,
  ])

/** What asks a machine where its door is served (`throughSh`): `banda
 * devices list`, whose `doors` are its tailnet addresses, as `tailscale
 * serve` there says them. */
export const doorsCommand = (banda: string | undefined, own: Own = channel) =>
  throughSh(banda, own, (b) => [`exec ${RUNTIME} ${b} devices list`])

/** `name` as a command there carries it: letters, digits, spaces and
 * `.`, `_`, `-`; "This device" when nothing is left. */
const nameThere = (name: string) =>
  name
    .replace(/[^\p{L}\p{N} ._-]/gu, "")
    .trim()
    .slice(0, 64) || "This device"

/** What Test runs there (`throughSh`): what the machine is, its banda's
 * version, and `banda status`, which starts nothing. */
export const probeCommand = (banda: string | undefined, own: Own = channel) =>
  throughSh(banda, own, (b) => [
    "uname -s",
    `${b} --version && exec ${RUNTIME} ${b} status`,
  ])

/** What Install runs there: `install.sh`, this build's own copy, through
 * `sh` whatever the login shell is, with `args` (ADR 0119, decision 8).
 * The script goes in the command itself, in base64, which every shell
 * takes as it is, fish's quotes too; so ssh needs no stdin. `args` are a
 * version and flags: letters, digits and `.+_-`. */
export const installCommand = (script: string, args: readonly string[]) =>
  [
    `echo ${Buffer.from(script).toString("base64")}`,
    "base64 -d",
    ["sh -s --", ...args.map((arg) => arg.replace(/[^\w.+-]/g, ""))].join(" "),
  ].join(" | ")

/** Whose engine `install.sh` puts there, first of its arguments: this
 * app's own, so a Banda puts Banda's and never Banda Dev's, which is what
 * the script takes when none is said (scripts/install.sh). A checkout's
 * build has no engine of its own to install, and says Banda Dev's as
 * before. */
export const installFor = (own: Own = channel) => [
  "--channel",
  own.folder === CHANNELS.stable.folder ? "stable" : "dev",
]

/** What `install.sh` said, line by line, each line's first word what it
 * is (scripts/install.sh): the machine, and once it is in place, its
 * version and folder. */
export function installedIn(lines: readonly string[]): {
  machine?: { os: string; arch: string; system: string }
  installed?: { version: string; path: string }
} {
  const said: ReturnType<typeof installedIn> = {}
  for (const line of lines) {
    const [word, ...rest] = line.split(" ")
    if (word === "machine" && rest.length >= 2) {
      const [os, arch, ...system] = rest
      said.machine = { os: os!, arch: arch!, system: system.join(" ") }
    }
    if ((word === "installed" || word === "present") && rest.length >= 2)
      said.installed = { version: rest[0]!, path: rest.slice(1).join(" ") }
  }
  return said
}

/** Why `install.sh` failed, from its last `failed <why>` line. */
export const failedIn = (errors: readonly string[]) =>
  errors
    .findLast((line) => line.startsWith("failed "))
    ?.slice("failed ".length)
    .trim()

/** What Stop Banda runs there (`throughSh`): its own `banda stop`, which
 * refuses while Agents work, unless `force`. */
export const stopCommand = (
  banda: string | undefined,
  force: boolean,
  own: Own = channel
) =>
  throughSh(banda, own, (b) => [
    `exec ${RUNTIME} ${b} stop${force ? " --force" : ""}`,
  ])

/** The arguments of an ssh that runs `remote` on `host`, patient for a
 * sign-in (`PATIENT`): no forward of the config's either. */
const commandArgs = (host: Entry, remote: string) => [
  ...PLAIN_SSH,
  ...PATIENT,
  "-o",
  "ClearAllForwardings=yes",
  "--",
  host.ssh,
  remote,
]

/** The arguments of the ssh that asks `host` how its engine runs, or
 * with `start` starts it. */
export const askArgs = (host: Entry, start = false) =>
  commandArgs(
    host,
    start ? startCommand(host.banda) : statusCommand(host.banda)
  )

/** A terminal's arguments: `remote` run at `ssh` on a terminal there,
 * with every option Banda's own ssh has but `-T` and BatchMode, so ssh
 * may ask what it needs, as a passphrase, and the program there has a
 * terminal: "Sign in to Claude on <name>" runs `claude` so (ADR 0119,
 * decision 8). */
export const terminalArgs = (ssh: string, remote: string) => [
  "-t",
  ...PLAIN_SSH.filter(
    (arg, at, all) =>
      arg !== "-T" && arg !== "BatchMode=yes" && all[at + 1] !== "BatchMode=yes"
  ),
  ...PATIENT,
  "-o",
  "ClearAllForwardings=yes",
  "--",
  ssh,
  remote,
]

/** The forward's arguments: this machine's loopback port `from` to port
 * `to` on that machine's loopback, and nothing else. It ends when it
 * cannot listen, and soon on a link gone silent (`QUICK`). */
export const forwardArgs = (host: Entry, from: number, to: number) => [
  "-N",
  ...PLAIN_SSH,
  ...QUICK,
  "-o",
  "ExitOnForwardFailure=yes",
  "-L",
  `127.0.0.1:${from}:127.0.0.1:${to}`,
  "--",
  host.ssh,
]

/** The forwards `ssh -G` says the config gives a host. Banda's own ssh drops
 * them (`ClearAllForwardings`), but that would drop the forward's own
 * too, so a host with any is refused. */
export const forwardsIn = (said: string) =>
  said
    .split("\n")
    .map((line) => line.trim().split(/\s+/)[0]?.toLowerCase() ?? "")
    .filter((key) =>
      ["localforward", "remoteforward", "dynamicforward"].includes(key)
    )

/** Why `host`, whose config `ssh -G` said, is refused for its forwards;
 * none when it has none. */
const forwardsWhy = (host: Entry, said: string) => {
  const forwards = [...new Set(forwardsIn(said))]
  return forwards.length > 0
    ? `ssh's config forwards ports for ${host.ssh} (${forwards.join(", ")}), which Banda would have to drop with its own`
    : undefined
}

/** A line ssh printed as the forward could not listen on this machine's
 * port: another program holds it. */
const NO_LISTEN = /^bind \[127\.0\.0\.1\]:\d+: |cannot listen to port: \d+$/

/** Tailscale's sign-in link in a line ssh printed, as Tailscale SSH's
 * check mode prints it and waits; no other link, nor one inside another. */
export function signInOf(line: string): string | undefined {
  const found =
    /(?<!\S)https:\/\/login\.tailscale\.com\/[A-Za-z0-9._~/?=&%+-]*/.exec(
      line
    )?.[0]
  if (!found || found.length > 300) return undefined
  const url = URL.parse(found)
  return url?.protocol === "https:" &&
    url.host === "login.tailscale.com" &&
    !url.username &&
    !url.password
    ? found
    : undefined
}

/** How many bytes of a line from ssh are read; the rest of a longer line
 * is dropped, so the other machine cannot make the window keep a line
 * with no end. */
const LINE_BYTES = 4096

/** `bytes` line by line, each cut at `most` bytes, as `Stream.splitLines`
 * would split them with no end to a line. */
export const linesOf = <E, R>(
  bytes: Stream.Stream<Uint8Array, E, R>,
  most = LINE_BYTES
) => {
  const decoder = new TextDecoder()
  const text = (parts: Uint8Array[]) =>
    decoder.decode(Buffer.concat(parts)).replace(/\r$/, "")
  return bytes.pipe(
    Stream.mapAccum(
      () => ({ parts: [] as Uint8Array[], size: 0 }),
      (line, chunk) => {
        const said: string[] = []
        let from = 0
        while (from <= chunk.length) {
          const end = chunk.indexOf(10, from)
          const piece = chunk.subarray(from, end < 0 ? chunk.length : end)
          const room = most - line.size
          if (room > 0 && piece.length > 0) {
            // A copy: a view keeps its whole chunk, so many short pieces
            // of long chunks would hold far more than `most` bytes.
            line.parts.push(new Uint8Array(piece.subarray(0, room)))
            line.size += Math.min(room, piece.length)
          }
          if (end < 0) break
          said.push(text(line.parts))
          line.parts = []
          line.size = 0
          from = end + 1
        }
        return [line, said] as const
      },
      { onHalt: (line) => (line.size > 0 ? [text(line.parts)] : []) }
    )
  )
}

/** A line from the other machine as the log takes it: no control
 * characters, cut short. */
const plain = (line: string) =>
  line
    .replace(/[\p{Cc}\p{Cf}]/gu, " ")
    .trim()
    .slice(0, 300)

/** What `banda devices list` prints there, of which only where its door
 * is served is read. */
const Listed = Schema.fromJsonString(
  Schema.Struct({
    ok: Schema.Struct({ doors: Schema.Array(Schema.String) }),
  })
)
/** What `banda devices add` prints there once this device is paired. */
const Added = Schema.fromJsonString(
  Schema.Struct({ ok: Schema.Struct({ id: Schema.String }) })
)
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
    build: Schema.optional(Schema.String),
    version: Schema.optional(Schema.String),
    // Its door, and the host key it proves there, where it has one.
    door: Schema.optional(Schema.Number),
    host_key: Schema.optional(Schema.String),
    // With none running: whether it stopped as asked; none from a Banda
    // older than this word.
    stopped: Schema.optional(Schema.Boolean),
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
          speaks: engine.protocol === PROTOCOL,
        }
      : null,
  }
}

/** How long Stop Banda waits for the engine there to stop: as long as
 * `banda stop` waits, and the link. */
const STOP_WAIT = 60_000

/** How long each wait is, in ms. */
export type Times = {
  /** After an ssh that ended, before the next; it doubles up to `longest`,
   * and is the first again after a host was live. */
  first: number
  longest: number
  /** After the host was refused, before it is tried again. */
  refused: number
  /** For the first line, and for the forward to answer. */
  answer: number
  /** For the Person to sign in to Tailscale, from its link. */
  signin: number
  /** For Test to answer. */
  test: number
  /** For a door on the tailnet to answer, and between two asks of it. */
  door: number
}

/** How long a window waits, where a test says nothing else. */
export const TIMES: Times = {
  first: 2_000,
  longest: 60_000,
  refused: 10 * 60_000,
  answer: 60_000,
  signin: 10 * 60_000,
  test: 30_000,
  door: 3_000,
}

/** How many ports the forward tries, as another program may take the one
 * picked before ssh listens on it. */
const PORT_TRIES = 3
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
  /** The device this window is at the machine of `hostKey`, where it is
   * in this machine's network (`OwnEngine.device`). */
  readonly device: (hostKey: string) => Effect.Effect<string | undefined>
  /** The port of this machine's loopback that this machine's engine
   * carries to the door of the machine of `hostKey`, dialled by this
   * device's key through `relay` (`network.dial`); none where it has no
   * engine to ask, or the engine would not. */
  readonly dial: (
    hostKey: string,
    relay: string,
    team?: DialledTeam
  ) => Effect.Effect<DialAnswer | undefined>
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

/** Keeps `host` reached for good: a go, and after one that ended, another
 * once the wait its end calls for is over. A host stopped there waits for
 * the page to ask (`start`): Banda never starts an engine the Person
 * stopped. With `held`, it waits so before its first go, as Stop Banda
 * stopped it. A refused one is tried again after a long wait, or as the
 * page asks. */
export const keep = (
  host: Listed,
  tell: Tell,
  run: Run,
  held?: Deferred.Deferred<void>,
  first = false
) =>
  host.ssh === undefined
    ? keepHeld(host, tell, run)
    : keepBySsh({ ...host, ssh: host.ssh }, tell, run, held, first)

/** Keeps `host`, which was joined at its door and has no ssh (ADR 0152,
 * decision 2), reached there as this machine's engine holds it
 * (`network.hold`; #3045): live, away or refused as the engine says, each
 * with its why, and gone to again at once as the page asks. It starts
 * nothing there: only ssh does. One this device keeps no pairing with is
 * refused, in words that say to add it again. */
const keepHeld = (host: Listed, { set, begin }: Tell, run: Run) =>
  Effect.gen(function* () {
    const { times } = run
    /** Whether the page asked, as the last hold ended: the engine goes
     * there again past its wait. */
    let asked = false
    while (true) {
      let next = yield* Deferred.make<void>()
      yield* begin(next)
      const kept = yield* toHold(host, run)
      let ended: Ended
      if (kept !== undefined && "away" in kept) {
        ended = away(kept.away)
        yield* set(linkOf(ended))
      } else if (kept === undefined || "refused" in kept) {
        // What no asking again changes is refused, and waits as long.
        const pairing = doorKept(host, run)
        ended =
          pairing !== undefined &&
          kept === undefined &&
          run.key !== undefined &&
          (pairing.door ?? host.door ?? pairing.relay ?? host.relay) ===
            undefined
            ? away("no road to it is kept here: neither its door nor a relay")
            : {
                state: "refused",
                why:
                  kept?.refused ??
                  (run.key === undefined
                    ? "a window served for development pairs with no machine"
                    : pairing === undefined
                      ? "this device keeps no pairing with it: remove it and add it again"
                      : "it says the host key that another machine proved"),
              }
        yield* set(linkOf(ended))
      } else
        ended = yield* Effect.scoped(
          Effect.gen(function* () {
            if (asked) yield* run.again(kept.hostKey)
            const hearing = yield* hearHold(run, kept.hostKey)
            // The page's Try again: the engine goes there again now, past
            // its wait.
            const again = Effect.forever(
              Effect.gen(function* () {
                yield* Deferred.await(next)
                next = yield* Deferred.make<void>()
                yield* begin(next)
                yield* run.again(kept.hostKey)
              })
            )
            return yield* Effect.raceFirst(
              follow(host, set, run, kept, hearing, false),
              again
            )
          })
        )
      // The engine ended its hold, or would not hold it: held again
      // after a wait, or as the page asks.
      const pause = ended.state === "refused" ? times.refused : times.first
      yield* Console.error(
        `banda: ${host.name} is ${ended.state}${"why" in ended ? ` (${ended.why})` : ""}; Banda holds it again in ${pause} ms, or when asked`
      )
      asked = yield* Effect.raceFirst(
        Effect.as(Effect.sleep(pause), false),
        Effect.as(Deferred.await(next), true)
      )
    }
  })

const keepBySsh = (
  host: Entry,
  { set, begin }: Tell,
  run: Run,
  held?: Deferred.Deferred<void>,
  /** The first go tries the door on the tailnet first (`once`), as this
   * machine woke or the Person said Try again: it is no new run of Banda,
   * and starts no engine that stopped there as asked. */
  first = false
) =>
  Effect.gen(function* () {
    const { times } = run
    const told = new Set<string>()
    const said = heard(host.name)
    /** Waits for the page to start the engine stopped there. */
    const stoppedUntil = (next: Deferred.Deferred<void>) =>
      Console.error(
        `banda: ${host.name}'s engine stopped as asked; Banda starts it again when asked`
      ).pipe(Effect.andThen(Deferred.await(next)))
    if (held) yield* stoppedUntil(held)
    let wait = times.first
    let quick = first
    // An engine stopped there as asked is started by the first go of a
    // run, and by one the page asked for.
    let start = !first || held !== undefined
    while (true) {
      // Made before the go, so it is there as soon as the host shows
      // stopped or refused.
      const next = yield* Deferred.make<void>()
      yield* begin(next)
      const ended: Ended = yield* Effect.scoped(
        once(host, set, said, told, run, quick, start).pipe(
          // Said before the scope closes; a live go said it as soon as it
          // ended.
          Effect.tap((ended) => (ended.live ? Effect.void : set(linkOf(ended))))
        )
      )
      if (ended.state === "refused") {
        yield* Console.error(
          `banda: ${host.name} is refused: ${ended.why}; Banda tries again in ${times.refused} ms, or when asked`
        )
        yield* Effect.raceFirst(
          Effect.sleep(times.refused),
          Deferred.await(next)
        )
        wait = times.first
        continue
      }
      if (ended.state === "stopped") {
        yield* stoppedUntil(next)
        wait = times.first
        start = true
        continue
      }
      quick = true
      // Once a go was live, its engine ran in this run of Banda: one that
      // stops as asked after is the Person's stop.
      if (ended.live) start = false
      if (ended.live) wait = times.first
      yield* Console.error(
        `banda: ${host.name} is away (${ended.why}); Banda tries again in ${wait} ms`
      )
      yield* Effect.sleep(wait)
      wait = Math.min(wait * 2, times.longest)
    }
  })

/** One go at `host`, in its own scope: the config checked, its engine
 * asked how it runs, and started where this go may, this device paired at
 * its door, and the live host until its door stops answering. */
const once = (
  host: Entry,
  set: (link: Link, address?: EngineAt) => Effect.Effect<void>,
  said: ReturnType<typeof heard>,
  told: Set<string>,
  run: Run,
  /** A go before ended, or this machine woke: the link broke, as after a
   * sleep, and the machine's door on the tailnet may answer before ssh is
   * back. The first go of a run is by ssh, which says its build anew. */
  quick = false,
  /** Whether this go starts an engine that stopped there as asked: the
   * first go of a run does, and one the page asked for. */
  start = false,
  /** Done once ssh is in: its door and relay are asked no more beside it. */
  sshIn?: Deferred.Deferred<void>
): Effect.Effect<Ended, never, Scope.Scope> => {
  /** Why its relay refused this device this go: ssh goes on, and says it
   * only if ssh does not reach the machine either. */
  let relayRefused: string | undefined
  return Effect.gen(function* () {
    const { times } = run
    const ahead = quick ? yield* toHold(host, run) : undefined
    if (ahead !== undefined && "hostKey" in ahead) {
      // Where the engine holds it, its door on the tailnet, then its
      // relay, before ssh, which the tailnet often carries too: for as
      // long as a door answers, and then beside ssh.
      const hearing = yield* hearHold(run, ahead.hostKey)
      const first = yield* wordWithin(hearing, times.door)
      if (first?.reach.state === "live")
        return yield* follow(host, set, run, ahead, hearing, true, first)
      if (first?.reach.state === "refused") relayRefused = first.reach.why
      // Then ssh, while the engine goes again as it waits: the first
      // live is taken.
      const inBy = yield* Deferred.make<void>()
      const won = yield* Effect.raceFirst(
        once(host, set, said, told, run, false, start, inBy).pipe(
          Effect.map((ended) => ({ ended }))
        ),
        liveBefore(hearing, inBy).pipe(Effect.map((live) => ({ live })))
      )
      if ("ended" in won) return won.ended
      return yield* follow(host, set, run, ahead, hearing, true, won.live)
    }
    /** When a sign-in link showed, which gives the Person longer. */
    let signin: number | undefined
    /** Logs `child`'s stderr, and takes Tailscale's sign-in link from it
     * while `asks` says ssh is not in yet: what comes after is the other
     * machine's. Each line goes to `also` too. Its fiber ends with the
     * stderr. */
    const watch = (
      child: ChildProcessSpawner.ChildProcessHandle,
      asks: () => boolean,
      also: (line: string) => void = () => {}
    ) =>
      Effect.forkScoped(
        linesOf(child.stderr).pipe(
          Stream.runForEach((line) =>
            Effect.gen(function* () {
              const url = asks() ? signInOf(line) : undefined
              if (url) {
                signin ??= yield* Clock.currentTimeMillis
                yield* set({ state: "signin", url })
              }
              also(line)
              yield* said(line)
            })
          ),
          Effect.ignore
        )
      )
    /** Waits as long as the host is given to answer, longer once a sign-in
     * link showed. */
    const late = Effect.gen(function* () {
      const began = yield* Clock.currentTimeMillis
      while (true) {
        const until = Math.max(
          began + times.answer,
          signin === undefined ? 0 : signin + times.signin
        )
        const now = yield* Clock.currentTimeMillis
        if (now >= until) return
        yield* Effect.sleep(until - now)
      }
    })
    const ssh = (args: string[]) =>
      run.spawner.spawn(command("ssh", args, run.env, "pipe"))
    /** Runs `banda status` there, or `banda start`: the first line it
     * printed and the code it ended with, or `late`. */
    const ask = (starts: boolean) =>
      Effect.scoped(
        Effect.gen(function* () {
          const child = yield* ssh(askArgs(host, starts))
          let line: string | undefined
          yield* watch(child, () => line === undefined)
          // Every line is read, so the pipe never fills; the first is the
          // one.
          const read = linesOf(child.stdout).pipe(
            Stream.runForEach((next) => Effect.sync(() => (line ??= next))),
            Effect.ignore
          )
          return yield* Effect.raceFirst(
            Effect.all([read, exited(child)], { concurrency: 2 }).pipe(
              Effect.map(([, code]) => ({ line, code }))
            ),
            Effect.as(late, "late" as const)
          )
        })
      )

    const config = yield* configOf(host, run).pipe(Effect.result)
    if (config._tag === "Failure")
      return { state: "refused", why: config.failure } satisfies Ended
    const forwards = forwardsWhy(host, config.success)
    if (forwards) return { state: "refused", why: forwards } satisfies Ended

    // Asked first, which starts nothing: an engine stopped there as asked
    // stays so, and any other that does not run is started.
    let engine: typeof Status.Type | undefined
    for (const starts of start ? [true] : [false, true]) {
      const asked = yield* ask(starts)
      if (asked === "late") return away(`${host.ssh} did not answer in time`)
      const status = yield* saidOf(host, asked, starts)
      if ("state" in status) return status
      engine = status
      if (engine.running) break
      if (!starts && engine.stopped !== false)
        return { state: "stopped" } satisfies Ended
    }
    if (!engine?.running) return away(`${channel.name} did not start there`)
    if (sshIn) yield* Deferred.succeed(sshIn, undefined)
    const { protocol, build, version, door, host_key: hostKey } = engine
    if (protocol !== PROTOCOL)
      return {
        state: "refused",
        why: `the engine there speaks protocol ${protocol}, this window ${PROTOCOL}`,
      } satisfies Ended
    // At its door, as the device this ssh login pairs here (ADR 0124,
    // decisions 6 and 7): the page holds no secret of that machine's
    // owner, and there is no other road.
    if (
      door === undefined ||
      !Number.isInteger(door) ||
      door < 1 ||
      door > 65_535 ||
      hostKey === undefined ||
      !HOST_KEY.test(hostKey)
    )
      return {
        state: "refused",
        why: `${channel.name} there is older than its door; update it there`,
      } satisfies Ended
    if (run.key === undefined)
      return {
        state: "refused",
        why: "this device has no key to pair with",
      } satisfies Ended
    if (!(yield* provedBy(host, hostKey, run)))
      return {
        state: "refused",
        why: "it says the host key that another machine proved",
      } satisfies Ended
    yield* set({ state: "connecting" })
    const paired = yield* pairedAt(host, run.key, run)
    if (paired === undefined) return away("it did not pair this device")
    const now = { build: buildOf(build), version: versionNamed(version) }
    const before = doorsKept(run)[host.ssh]
    doorsKept(run, {
      [host.ssh]: {
        ...now,
        hostKey,
        device: paired,
        door: before?.hostKey === hostKey ? before.door : undefined,
      },
    })
    // Where its door is served is asked beside the go, for the next.
    yield* Effect.forkScoped(servedAt(host, run))
    // ssh is in: its door on the tailnet, as the engine holds it, else
    // its forward, not the relay. Paired anew, a refusal there is gone to
    // again.
    const there = yield* toHold(host, run)
    if (there !== undefined && "hostKey" in there) {
      const hearing = yield* hearHold(run, there.hostKey)
      let first = yield* wordWithin(hearing, times.door)
      if (first?.reach.state === "refused") {
        yield* run.again(there.hostKey)
        first = yield* wordWithin(hearing, times.door)
      }
      if (first?.reach.state === "live" && first.reach.road === "door")
        return yield* follow(host, set, run, there, hearing, true, first)
      yield* hearing.stop
    }

    for (let tries = 1; ; tries++) {
      const ended: Ended | "again" = yield* Effect.scoped(
        Effect.gen(function* () {
          const from = yield* freePort
          const forward = yield* ssh(forwardArgs(host, from, door))
          let listening = false
          /** Whether ssh said it could not listen on the port. */
          let taken = false
          const reading = yield* watch(
            forward,
            () => !listening,
            (line) => {
              if (!listening && NO_LISTEN.test(line)) taken = true
            }
          )
          const answered = yield* Effect.raceAll([
            answers(host, from, Number(forward.pid), run).pipe(
              Effect.as("answers" as const)
            ),
            exited(forward).pipe(Effect.map((code) => ({ forward: code }))),
            late.pipe(
              Effect.as(
                away(`the forward to ${host.ssh} did not answer in time`)
              )
            ),
          ])
          if (answered !== "answers" && "forward" in answered) {
            // What it said as it ended is all read first.
            yield* Fiber.join(reading).pipe(Effect.timeoutOption("1 second"))
            // Only a port another program holds is a reason for another;
            // else the host waits as after any end.
            return taken
              ? "again"
              : away(
                  `the forward to ${host.ssh} ended before it answered (code ${answered.forward})`
                )
          }
          if (answered !== "answers") return answered
          listening = true
          const url = `ws://127.0.0.1:${from}/ws`
          const answering = doorAnswers(url, hostKey, times.door)
          if (!(yield* answering))
            return away("its door did not answer through the forward")
          const ours = yield* run.own
          if (
            (now.build !== ours.build || now.version !== ours.version) &&
            !told.has(`${now.build} ${now.version}`)
          ) {
            told.add(`${now.build} ${now.version}`)
            yield* Console.error(
              `banda: ${host.name} runs Banda ${now.version} (build ${now.build}), this window ${ours.version} (build ${ours.build})`
            )
          }
          yield* set(
            { state: "live", ...now, own: ours, route: "ssh" },
            { url, door: { device: paired, hostKey } }
          )
          yield* Console.info(
            `banda: ${host.name} is live, through loopback port ${from}`
          )
          const end = yield* Effect.raceFirst(
            silent(answering, times.door, "its door stopped answering"),
            exited(forward).pipe(
              Effect.map((code) =>
                away(`the forward to ${host.ssh} ended (code ${code})`)
              )
            )
          )
          // Forgotten the moment it ended, before the forward is stopped.
          yield* set(linkOf(end))
          return { ...end, live: true }
        })
      )
      if (ended !== "again") return ended
      if (tries === PORT_TRIES)
        return away(`the forward to ${host.ssh} could not listen`)
      yield* Console.error(
        `banda: the forward to ${host.ssh} could not listen on its port; it tries another`
      )
    }
  }).pipe(
    Effect.catch((error: { message: string }) =>
      Console.error(`banda: ${host.name}: ${error.message}`).pipe(
        Effect.as(away("ssh did not start"))
      )
    ),
    Effect.flatMap((ended) =>
      relayRefused !== undefined && ended.state === "away" && !ended.live
        ? Console.error(
            `banda: ${host.name}: ssh did not reach it either${"why" in ended ? ` (${ended.why})` : ""}`
          ).pipe(Effect.as<Ended>({ state: "refused", why: relayRefused }))
        : Effect.succeed(ended)
    )
  )
}

/** What this device keeps of a machine it paired at, by its address, to
 * reach its door on the tailnet: the host key it proved, the device this
 * one is there, its build as its last go over ssh said it, and where its
 * door is served, once it said. */
export type Door = {
  hostKey: string
  device: string
  build: string | null
  version: string | null
  door?: string
  /** The relay it is reached at by its host key, as it said once joined
   * at its door (ADR 0177, decision 4): its entry's `relay` goes first. */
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

/** Asks `host` where its door is served, over ssh, and keeps the first
 * address for the next go; one that serves none is kept with none. */
const servedAt = (host: Entry, run: Run) =>
  outputOf(run, "ssh", commandArgs(host, doorsCommand(host.banda))).pipe(
    Effect.flatMap(([said]) => Schema.decodeUnknownEffect(Listed)(said.trim())),
    Effect.map((listed) => {
      const kept = doorsKept(run)[host.ssh]
      const door = listed.ok.doors.find(isDoor)
      if (kept && kept.door !== door)
        doorsKept(run, { [host.ssh]: { ...kept, door } })
    }),
    Effect.ignore
  )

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

/** Pairs this device, by `key`, on `host` over its ssh login: its device
 * there, or none, said in the log, when that machine would not. */
const pairedAt = (host: Entry, key: string, run: Run) =>
  outputOf(
    run,
    "ssh",
    commandArgs(host, pairCommand(host.banda, key, hostname()))
  ).pipe(
    Effect.flatMap(([said]) => Schema.decodeUnknownEffect(Added)(said.trim())),
    Effect.map((added): string | undefined => added.ok.id),
    Effect.timeoutOrElse({
      duration: run.times.answer,
      orElse: () => Effect.fail(new Error("it did not answer in time")),
    }),
    Effect.catch(() =>
      Console.error(`banda: ${host.name} did not pair this device`).pipe(
        Effect.as(undefined)
      )
    )
  )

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

/** What `banda status` or `banda start` (`starts`) said there, from the
 * first line it printed and the code it ended with; or how the go ends:
 * 255 is ssh's own failure, 127 no `banda` there, 2 from `banda start`
 * an engine it could not start, as on a Mac with nobody logged in at its
 * screen. */
const saidOf = (
  host: Entry,
  asked: { line: string | undefined; code: number },
  starts: boolean
): Effect.Effect<Ended | typeof Status.Type> => {
  const { line = "", code } = asked
  const ssh = sshEnded(host, code)
  if (ssh) return Effect.succeed(away(ssh))
  if (code === NOT_FOUND)
    return Effect.succeed({ state: "refused", why: notFound(host) })
  if (starts && code === BROKEN)
    return Effect.succeed(
      away(
        `${channel.name} could not start there, or nobody is logged in there`
      )
    )
  return Option.match(
    code === 0 ? Schema.decodeUnknownOption(Status)(line) : Option.none(),
    {
      onNone: () => refusalIn(host, line),
      onSome: (status) => Effect.succeed(status),
    }
  )
}

/** banda's refusal there, as the page may say it: its code, when plain. */
const refusedWords = (code: string) =>
  `banda there refused (${/^[a-z_]{1,32}$/.test(code) ? code : "?"})`

/** A first line that is not where the engine listens: `banda`'s refusal,
 * as of a protocol this build does not speak, or else not Banda's. */
const refusalIn = (host: Entry, line: string) =>
  Option.match(Schema.decodeUnknownOption(Refusal)(line), {
    onNone: () => Effect.succeed(away(UNEXPECTED)),
    onSome: ({ error }) =>
      Console.error(
        `banda: ${host.name}'s banda refused: ${plain(error.message)}`
      ).pipe(
        Effect.as<Ended>({
          state: "refused",
          why:
            error.code === "protocol"
              ? "Banda there is of another build, which does not speak this one's protocol"
              : refusedWords(error.code),
        })
      ),
  })

/** How many lines of what a command there prints are kept. */
const LINES_KEPT = 8

/** What came of a command run there over ssh: the lines it printed, up
 * to `LINES_KEPT`, and the code it ended with; Tailscale's sign-in link,
 * as ssh waits for the Person before it is in; or `late`. */
type Ran =
  { lines: string[]; errors: string[]; code: number } | { url: string } | "late"

/** Runs `remote` on `host` over ssh, as the go's own ssh runs it, for
 * at most `wait` ms (`Ran`). Its stderr is logged as the go's, and
 * its last lines kept; `told` hears each line of its stdout as it comes. */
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

/** A port free on this machine's loopback now. */
const freePort = Effect.callback<number, Error>((resume) => {
  const server = createServer()
  server.once("error", (error) => resume(Effect.fail(error)))
  server.listen(0, "127.0.0.1", () => {
    const { port } = server.address() as AddressInfo
    server.close(() => resume(Effect.succeed(port)))
  })
})

/** Waits until the forward, process `pid`, listens on loopback port
 * `port`. A program that took the port first is not it, though it
 * answers: ssh's arguments show the port to every user of this machine,
 * and the page would say its hello to what answers there. */
const answers = (host: Entry, port: number, pid: number, run: Run) =>
  Effect.gen(function* () {
    let told = false
    while (true) {
      if (yield* takes(port)) {
        if (yield* heldBy(pid, port, run)) return
        if (!told)
          yield* Console.error(
            `banda: another program listens on port ${port}, not the forward to ${host.ssh}; Banda waits for the forward`
          )
        told = true
      }
      yield* Effect.sleep(100)
    }
  })

/** Whether process `pid` holds the listening socket of loopback port
 * `port`: on Linux as /proc says, on macOS lsof, on Windows netstat. Not
 * known is no. */
const heldBy = (
  pid: number,
  port: number,
  run: Run
): Effect.Effect<boolean> => {
  switch (process.platform) {
    case "linux":
      return Effect.sync(() => heldOnLinux(pid, port))
    case "darwin":
      return outputOf(run, "/usr/sbin/lsof", [
        "-nP",
        "-a",
        "-p",
        String(pid),
        `-iTCP@127.0.0.1:${port}`,
        "-sTCP:LISTEN",
        "-t",
      ]).pipe(
        Effect.map(([said]) => said.split("\n").includes(String(pid))),
        Effect.orElseSucceed(() => false)
      )
    case "win32":
      return outputOf(run, "netstat", ["-ano", "-p", "TCP"]).pipe(
        Effect.map(([said]) => listenersIn(said, port).includes(pid)),
        Effect.orElseSucceed(() => false)
      )
    default:
      return Effect.succeed(false)
  }
}

const takes = (port: number) =>
  Effect.callback<boolean>((resume) => {
    const socket = createConnection({ host: "127.0.0.1", port })
    socket.once("connect", () => {
      socket.destroy()
      resume(Effect.succeed(true))
    })
    socket.once("error", () => {
      socket.destroy()
      resume(Effect.succeed(false))
    })
    return Effect.sync(() => socket.destroy())
  })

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
