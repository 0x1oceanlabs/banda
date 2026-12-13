/**
 * Other machines' engines, as the window keeps them (ADR 0081, decision
 * 4). `hosts.toml`, in the config folder, names each host; only main
 * reads it, and writes it as the page adds, changes or takes out a host,
 * its comments, its other hosts and a hand edit made meanwhile kept
 * (`rewrite`). It applies as it changes (ADR 0095, decision 9): a host
 * that comes is reached, one that goes has its ssh ended, and one whose
 * `ssh` or `banda` changed is reached again. Beside the file's are the
 * machines this device was handed (`hand`), reached at their doors and
 * not written there.
 *
 * How each is reached, at its door on the tailnet or over ssh, and said
 * live or away, is routes.ts's: this keeps which hosts there are, their
 * states as the page reads them, and what the page asks of them (add,
 * join, change, take out, Test, start, Stop Banda).
 *
 * Test asks what is at an address and starts nothing there (#837): what
 * the machine is and its own name and icon, the `banda` found and its
 * build, and whether its engine runs, as `banda status` says. Stop Banda
 * there is that machine's own `banda stop`.
 */
import { mkdirSync, readFileSync, statSync, watch } from "node:fs"
import { homedir, hostname } from "node:os"
import { basename, dirname, join } from "node:path"
import { Refused, writeWholeIf } from "@banda/desktop-kit"
import {
  type DoorFound,
  type RelayRefused,
  doorSocket,
  doorWords,
  type EngineAt,
  type HostEntry,
  type HostState,
  type HostTest,
} from "@banda/core"
import { parse } from "smol-toml"
import { askBy, type DeviceKey, helloTo } from "./key"
import {
  Cause,
  Console,
  Context,
  Deferred,
  Effect,
  Fiber,
  Layer,
  Option,
  Queue,
  Semaphore,
  Stream,
  SubscriptionRef,
} from "effect"
import { ChildProcessSpawner } from "effect/process"
import type { Machine } from "@banda/contract/network"
import { OwnEngine } from "./engine"
import { Program, versionOf } from "./program"
import {
  cleaned,
  DEVICE,
  doorAnswers,
  doorsKept,
  type Door,
  HOST_KEY,
  installThere,
  keep,
  lineAt,
  type Link,
  type Listed,
  isDoor,
  ownOf,
  probe,
  provedKept,
  RELAY,
  relayKept,
  type Run,
  stopThere,
  type Tell,
  toHold,
  type Times,
  TIMES,
  whereOf,
} from "./routes"
import {
  addedAs,
  handedFrom,
  joinedOf,
  KEPT,
  machineOf,
  NAME,
  nameFrom,
} from "./joined"

/** A host's name: plain, and none of the names Banda keeps for its own. */
/** Where ssh goes: a Host of the ssh config, `user@machine` or an
 * `ssh://` link, in characters no shell takes for its own, should a
 * `ProxyCommand` hand it one; not an option. */
const DESTINATION = /^(?!-)[A-Za-z0-9._@:[\]/-]+$/
/** The `banda` there: a whole path, or one from home, in characters the
 * remote shell takes as they are. */
const BANDA = /^(?:\/|~\/)[A-Za-z0-9._/~-]+$/

/** `hosts.toml`'s `text` as TOML, or why it is not. */
function tableOf(text: string): Record<string, unknown> | string {
  try {
    return parse(text)
  } catch (error) {
    return `it is not TOML: ${String(error).split("\n")[0]}`
  }
}

/** The good hosts of `hosts.toml`'s `text`, and why each other one is
 * refused. A host with no `banda` runs this build's own there, as the
 * window finds it (`throughSh`). */
export function hostsOf(text: string): { hosts: Listed[]; refused: string[] } {
  const table = tableOf(text)
  return typeof table === "string"
    ? { hosts: [], refused: [table] }
    : hostsIn(table)
}

/** The good hosts of `hosts.toml`'s `table`, and why each other is
 * refused: one no good, or one of a machine an earlier host reaches, as
 * Add and a change refuse it (`reachedBy`). */
function hostsIn(table: Record<string, unknown>): {
  hosts: Listed[]
  refused: string[]
} {
  const listed = table.hosts
  if (listed === undefined) return { hosts: [], refused: [] }
  if (!Array.isArray(listed))
    return { hosts: [], refused: ["`hosts` is not a list of [[hosts]]"] }
  const hosts: Listed[] = []
  const refused: string[] = []
  listed.forEach((entry: unknown, at) => {
    const why =
      refusalOf(entry, hosts) ??
      reachedBy(entry as { ssh?: string; door?: string }, hosts)
    if (why) refused.push(`host ${at + 1}: ${why}; it is left out`)
    else {
      const { name, ssh, door, banda, relay } = entry as Record<string, string>
      hosts.push({ name: name!, ssh, door, banda, relay })
    }
  })
  return { hosts, refused }
}

/** Why `entry` is no good beside `taken`; none when it is. */
function refusalOf(
  entry: unknown,
  taken: readonly { name?: unknown }[]
): string | undefined {
  if (typeof entry !== "object" || entry === null || Array.isArray(entry))
    return "it is not a table"
  const { name, ssh, banda, door, relay } = entry as Record<string, unknown>
  if (typeof name !== "string" || !NAME.test(name))
    return "`name` is not lowercase letters, digits and -"
  if (KEPT.has(name)) return `\`name\` ${JSON.stringify(name)} is Banda's own`
  if (taken.some((one) => one.name === name))
    return `\`name\` ${JSON.stringify(name)} is taken by an earlier host`
  if (relay !== undefined && (typeof relay !== "string" || !RELAY.test(relay)))
    return "`relay` is not an http or https address with no path"
  return addressRefusal(ssh, banda, door, relay)
}

/** Why `ssh`, `banda` and `door` are no good; none when they are. A host
 * has an `ssh` or a `door`, or both, or a `relay` alone, as one joined
 * through its relay (ADR 0177, decision 5). */
function addressRefusal(
  ssh: unknown,
  banda: unknown,
  door?: unknown,
  relay?: unknown
): string | undefined {
  if (
    (ssh !== undefined || (door === undefined && relay === undefined)) &&
    (typeof ssh !== "string" || !DESTINATION.test(ssh))
  )
    return "`ssh` is not letters, digits and . _ @ : [ ] / -, not starting with -"
  if (door !== undefined && (typeof door !== "string" || !isDoor(door)))
    return "`door` is not an https address with no path"
  if (banda !== undefined && (typeof banda !== "string" || !BANDA.test(banda)))
    return "`banda` is not a whole path or one from ~/, in letters, digits and . _ / ~ -"
  return undefined
}

/** What the file `file` holds: its text, none when it is not there, or
 * why it cannot be read. */
function textOf(file: string): { text: string } | { why: string } {
  try {
    return { text: readFileSync(file, "utf8") }
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return { text: "" }
    return { why: `it cannot be read: ${String(error)}` }
  }
}

/** What changes from hosts `before` to hosts `after`, by name: the hosts
 * that come, those that go, and those whose `ssh`, `door` or `banda`
 * changed, which are reached again. */
export function diffOf(before: readonly Listed[], after: readonly Listed[]) {
  const was = new Map(before.map((one) => [one.name, one]))
  const now = new Set(after.map(({ name }) => name))
  const names = (list: readonly Listed[]) => list.map(({ name }) => name)
  return {
    added: names(after.filter(({ name }) => !was.has(name))),
    removed: names(before.filter(({ name }) => !now.has(name))),
    changed: names(
      after.filter((one) => {
        const old = was.get(one.name)
        return (
          old &&
          (old.ssh !== one.ssh ||
            old.door !== one.door ||
            old.banda !== one.banda ||
            old.relay !== one.relay ||
            old.handed?.hostKey !== one.handed?.hostKey ||
            old.handed?.device !== one.handed?.device)
        )
      })
    ),
  }
}

/** The hosts listed in `table` as they are written, good or not. */
const listOf = (table: Record<string, unknown>): unknown[] =>
  Array.isArray(table.hosts) ? table.hosts : []

/** `value` as JSON with each table's keys in order, so two tables compare
 * by what they hold. */
const canonical = (value: unknown) =>
  JSON.stringify(value, (_, held: unknown) =>
    held && typeof held === "object" && !Array.isArray(held)
      ? Object.fromEntries(
          Object.entries(held).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
        )
      : held
  )

/** Banda's words for a `hosts.toml` it would not change as asked. */
const LAID_OUT =
  "hosts.toml is written in a way Banda cannot change safely: change it by hand"

/** `text`, once it reads as `table`, which Banda's change made of the
 * file's; else why not. */
function checked(
  text: string,
  table: Record<string, unknown>
): { text: string } | { why: string } {
  const read = tableOf(text)
  return typeof read !== "string" && canonical(read) === canonical(table)
    ? { text }
    : { why: LAID_OUT }
}

/** `text` with `entry` as a new `[[hosts]]` at its end, the rest as it
 * was; or why it cannot be. Its values are plain (`refusalOf`), so JSON's
 * quotes are TOML's. */
export function addedTo(
  text: string,
  entry: Listed
): { text: string } | { why: string } {
  const table = tableOf(text)
  if (typeof table === "string") return { why: `hosts.toml: ${table}` }
  const added = {
    name: entry.name,
    ...(entry.ssh === undefined ? {} : { ssh: entry.ssh }),
    ...(entry.door === undefined ? {} : { door: entry.door }),
    ...(entry.banda === undefined ? {} : { banda: entry.banda }),
    ...(entry.relay === undefined ? {} : { relay: entry.relay }),
  }
  const lines = [
    "[[hosts]]",
    ...Object.entries(added).map(([key, value]) => `${key} = "${value}"`),
  ]
  const before = text.trimEnd()
  return checked(`${before ? `${before}\n\n` : ""}${lines.join("\n")}\n`, {
    ...table,
    hosts: [...listOf(table), added],
  })
}

/** A line that starts a table, and one that starts a `[[hosts]]`. */
const HEADER = /^\s*\[\[?[^[\]=#]+\]\]?\s*(?:#.*)?$/
const HOSTS = /^\s*\[\[\s*hosts\s*\]\]\s*(?:#.*)?$/
const COMMENT = /^\s*#/

/** Host `name` in `hosts.toml`'s `text`: the file as a table, its hosts
 * and where `name` is among them, the file's lines, those that start a
 * table, and the one that starts its `[[hosts]]`; or why it cannot be
 * found safely. */
function blockOf(
  text: string,
  name: string
):
  | {
      table: Record<string, unknown>
      listed: unknown[]
      at: number
      lines: string[]
      headers: number[]
      header: number
    }
  | { why: string } {
  const table = tableOf(text)
  if (typeof table === "string") return { why: `hosts.toml: ${table}` }
  const listed = listOf(table)
  const at = listed.findIndex(
    (one) => (one as Record<string, unknown> | null)?.name === name
  )
  if (at < 0) return { why: noHostWords(name) }
  const lines = text.split("\n")
  const headers = lines.flatMap((line, index) =>
    HEADER.test(line) ? [index] : []
  )
  const header = headers.filter((index) => HOSTS.test(lines[index]!))[at]
  if (header === undefined) return { why: LAID_OUT }
  return { table, listed, at, lines, headers, header }
}

/** `text` with host `name` taken out, the rest as it was: its
 * `[[hosts]]`, what it holds, and the comment just above it, unless that
 * starts the file; or why it cannot be. */
export function removedFrom(
  text: string,
  name: string
): { text: string } | { why: string } {
  const block = blockOf(text, name)
  if ("why" in block) return block
  const { table, listed, at, lines, headers, header } = block
  /** Where the block of the table at line `index` starts: at the comment
   * just above it, unless that starts the file. */
  const startOf = (index: number) => {
    let start = index
    while (start > 0 && COMMENT.test(lines[start - 1]!)) start -= 1
    return start === 0 ? index : start
  }
  const next = headers.find((index) => index > header)
  const kept = [
    ...lines.slice(0, startOf(header)),
    ...(next === undefined ? [] : lines.slice(startOf(next))),
  ]
  const left = kept.join("\n").trimEnd()
  const rest = Object.fromEntries(
    Object.entries(table).filter(([key]) => key !== "hosts")
  )
  const others = listed.filter((_, index) => index !== at)
  return checked(
    left ? `${left}\n` : "",
    others.length > 0 ? { ...rest, hosts: others } : rest
  )
}

/** A line that gives `key` a plain string, with or without a comment
 * after it: `ssh = "roma@arc"   # at home`. */
const keyLine = (key: string) =>
  new RegExp(`^(\\s*${key}\\s*=\\s*)(?:"[^"\\\\]*"|'[^']*')(\\s*(?:#.*)?)$`)
const BLANK = /^\s*(?:#.*)?$/

/** `text` with host `name`'s `ssh` and `banda` set in place as `change`
 * says, an empty one taken out: the line that holds each, its comment
 * kept, or a new line after the host's last; its other keys, the
 * comments and every other host as they were. Or why it cannot be. Its
 * values are plain (`addressRefusal`), so JSON's quotes are TOML's. */
export function setIn(
  text: string,
  name: string,
  change: { ssh?: string; banda?: string }
): { text: string } | { why: string } {
  const block = blockOf(text, name)
  if ("why" in block) return block
  const { table, listed, at, lines, headers, header } = block
  let end = headers.find((index) => index > header) ?? lines.length
  const now: Record<string, unknown> = { ...(listed[at] as object) }
  for (const key of ["ssh", "banda"] as const) {
    const value = change[key]
    if (value === undefined || (now[key] ?? "") === value) continue
    const line = keyLine(key)
    const held = lines.findIndex(
      (one, index) => index > header && index < end && line.test(one)
    )
    if (value === "") {
      delete now[key]
      if (held < 0) continue
      lines.splice(held, 1)
      end -= 1
    } else {
      now[key] = value
      if (held >= 0)
        lines[held] = lines[held]!.replace(
          line,
          (_, before: string, after: string) => `${before}"${value}"${after}`
        )
      else {
        let last = end - 1
        while (last > header && BLANK.test(lines[last]!)) last -= 1
        lines.splice(last + 1, 0, `${key} = "${value}"`)
        end += 1
      }
    }
  }
  return checked(lines.join("\n"), {
    ...table,
    hosts: listed.map((one, index) => (index === at ? now : one)),
  })
}

/** The hosts listed in `text`'s `table` that are tables, good or not. */
const tablesIn = (table: Record<string, unknown> | string) =>
  (typeof table === "string" ? [] : listOf(table)).filter(
    (one): one is { name?: unknown; ssh?: unknown; door?: unknown } =>
      typeof one === "object" && one !== null && !Array.isArray(one)
  )

/** Why a host at `ssh`, or at `door`, cannot go beside the hosts
 * `others`: one of them reaches its machine already, at this address or
 * another (`machineOf`), as `roma@arc` and `arc` do, or at this door. */
function reachedBy(
  { ssh, door }: { ssh?: string; door?: string },
  others: readonly { name?: unknown; ssh?: unknown; door?: unknown }[]
): string | undefined {
  const machine = ssh === undefined ? undefined : machineOf(ssh)
  const there = others.find(
    (one) =>
      (machine !== undefined &&
        typeof one.ssh === "string" &&
        machineOf(one.ssh) === machine) ||
      (door !== undefined && one.door === door)
  )
  if (!there) return undefined
  const name = typeof there.name === "string" ? there.name : (machine ?? door)
  return `${name} is in hosts.toml already`
}

/** `hosts.toml`'s `text` with `machine` added (`addedTo`), and the entry
 * written: its name made from `ssh`, or from its door's address, when it
 * has none. Or why not: a host Banda refuses, a name taken, or a machine
 * there already. */
export function addOf(
  text: string,
  machine: {
    name?: string
    ssh?: string
    door?: string
    banda?: string
    relay?: string
  }
): { text: string; value: Listed } | { why: string } {
  const taken = tablesIn(tableOf(text))
  const at =
    machine.ssh ?? (machine.door === undefined ? "" : doorWords(machine.door))
  const entry: Listed = {
    name: machine.name || nameFrom(at, taken),
    ...(machine.ssh === undefined ? {} : { ssh: machine.ssh }),
    ...(machine.door === undefined ? {} : { door: machine.door }),
    ...(machine.banda ? { banda: machine.banda } : {}),
    ...(machine.relay === undefined ? {} : { relay: machine.relay }),
  }
  const why = refusalOf(entry, taken) ?? reachedBy(entry, taken)
  if (why) return { why }
  const added = addedTo(text, entry)
  return "why" in added ? added : { text: added.text, value: entry }
}

/** `hosts.toml`'s `text` with host `name`'s `ssh` or `banda` changed as
 * `change` says (`setIn`), an empty `banda` none; and the entry written.
 * Or why not: no such host, an address Banda refuses, or one of a
 * machine another host reaches. */
export function setOf(
  text: string,
  name: string,
  change: { ssh?: string; banda?: string }
): { text: string; value: Listed } | { why: string } {
  const table = tableOf(text)
  if (typeof table === "string") return { why: `hosts.toml: ${table}` }
  const listed = tablesIn(table)
  const at = listed.findIndex((one) => one.name === name)
  const was = listed[at] as Record<string, unknown> | undefined
  if (!was) return { why: noHostWords(name) }
  const banda = change.banda ?? was.banda
  // An empty ssh is none, for a machine that keeps its door.
  const ssh =
    change.ssh === "" && was.door !== undefined
      ? undefined
      : (change.ssh ?? was.ssh)
  const entry = {
    name,
    ...(ssh === undefined ? {} : { ssh }),
    ...(was.door === undefined ? {} : { door: was.door }),
    ...(banda === undefined || banda === "" ? {} : { banda }),
    ...(was.relay === undefined ? {} : { relay: was.relay }),
  }
  // Only an address moved to another machine is checked, so a machine the
  // file has twice from before stays editable. One joined at its door
  // that gets an ssh address has none to have moved from.
  const moved =
    typeof ssh === "string" &&
    (typeof was.ssh !== "string" || machineOf(ssh) !== machineOf(was.ssh))
  const others = listed.filter((_, index) => index !== at)
  const why =
    refusalOf(entry, listed.slice(0, at)) ??
    (moved ? reachedBy({ ssh: String(ssh) }, others) : undefined)
  if (why) return { why }
  const set = setIn(text, name, change)
  return "why" in set ? set : { text: set.text, value: entry as Listed }
}

/** Banda's words for a `hosts.toml` that changed by hand again as Banda
 * wrote it. */
const CHANGED = "hosts.toml changed while Banda wrote it; try again"

/** Changes `file` as `edit` makes its text, written whole, and gives what
 * `edit` says of it; or why not. Just before the rename the file is read
 * again: a change by hand since `edit` read it is not lost, as `edit`
 * runs once more on the file as it is then; should it change again,
 * Banda refuses. A text `edit` leaves as it was is not written. */
export function rewrite<A>(
  file: string,
  edit: (text: string) => { text: string; value: A } | { why: string }
): { value: A } | { why: string } {
  for (let tries = 0; tries < 2; tries++) {
    const read = textOf(file)
    if ("why" in read) return { why: `hosts.toml ${read.why}` }
    const made = edit(read.text)
    if ("why" in made) return made
    const done = { value: made.value }
    if (made.text === read.text) return done
    const still = () => {
      const now = textOf(file)
      return "text" in now && now.text === read.text
    }
    try {
      if (writeWholeIf(file, made.text, modeOf(file), still)) return done
    } catch (error) {
      return { why: `hosts.toml cannot be written: ${String(error)}` }
    }
  }
  return { why: CHANGED }
}

/** The Hosts of an ssh config's `text` to suggest for Add, in their
 * order, once each: no pattern (`*`, `?`, `!`), none that is not a
 * destination Banda takes, and none of a machine `taken` reaches already.
 * A Match names no Host. */
export function suggestionsOf(
  text: string,
  taken: readonly Listed[]
): string[] {
  const reached = new Set(
    taken.flatMap(({ ssh }) => (ssh === undefined ? [] : [machineOf(ssh)]))
  )
  const found = new Set<string>()
  for (const line of text.split(/\r?\n/)) {
    const [, keyword, rest = ""] =
      /^\s*(\w+)(?:\s*=\s*|\s+)(.*)$/.exec(line) ?? []
    if (keyword?.toLowerCase() !== "host") continue
    // A quoted name is one word, as ssh reads it; one with a space or a
    // quote left is no destination.
    for (const [word, quoted] of rest
      .replace(/\s#.*$/, "")
      .matchAll(/"([^"]*)"|\S+/g)) {
      const alias = quoted ?? word
      if (
        alias &&
        !/[*?!]/.test(alias) &&
        DESTINATION.test(alias) &&
        !reached.has(machineOf(alias))
      )
        found.add(alias)
    }
  }
  return [...found]
}

/** How long `hosts.toml` is left alone after a change before it is read,
 * as an editor may write it in steps. */
const SETTLE = 300

/** A host as main keeps it: its entry, which the page's Settings show
 * and change, its state, its address while live, which go at it this is,
 * and what starts the next go at once while it is stopped or refused. */
type Kept = {
  readonly name: string
  readonly ssh?: string
  readonly door?: string
  readonly banda?: string
  readonly relay?: string
  readonly link: Link
  readonly address?: EngineAt
  readonly go: number
  readonly next?: Deferred.Deferred<void>
}

/**
 * Calls `back` each time this machine's network is back: `online`, asked
 * every `every` ms, says it is there after it said it was not. Main tries
 * the machines that are away again then (`Hosts.woke`), as when it wakes.
 * Its timer keeps no process running; how to stop it.
 */
export function onBack(online: () => boolean, back: () => void, every = 3000) {
  let was = online()
  const timer = setInterval(() => {
    const now = online()
    if (now && !was) back()
    was = now
  }, every)
  timer.unref()
  return () => clearInterval(timer)
}

/** Other machines' engines (the module's words). */
export class Hosts extends Context.Service<
  Hosts,
  {
    /** Each host of `hosts.toml`, as it is now, with its entry there. */
    readonly current: Effect.Effect<HostState[]>
    /** The hosts, now and each time one changes. */
    readonly changes: Stream.Stream<HostState[]>
    /** Where the page may connect besides this machine
     * (os-window/page.ts), each a door's host with its port where it has
     * one: the doors the hosts are reached at now, and the last one `door`
     * found, which the page asks at next. A machine reached through its
     * relay is at this machine's loopback, and names none. */
    readonly doors: Effect.Effect<readonly string[]>
    /** Where host `name`'s engine listens, through the forward: it waits
     * while the host connects, and while its engine is stopped there, and
     * tries a refused one again at once; it fails for one refused, or not
     * in `hosts.toml`, or taken out of it meanwhile. */
    readonly address: (name: string) => Effect.Effect<EngineAt, Refused>
    /** Where host `name`'s engine listens now, through the forward; none
     * while it is not live, and for one not in `hosts.toml`. For a gesture,
     * which goes now or says why not (ADR 0106, law 4), where `address`
     * would wait for the link. */
    readonly addressNow: (name: string) => Effect.Effect<EngineAt | undefined>
    /** As `address`, for a read of a file's bytes: it waits while the link
     * is down, and starts no go of its own, so it fails at once for one
     * refused. Whatever a page asks for, it is no one asking to try that
     * machine again. */
    readonly addressWhenBack: (name: string) => Effect.Effect<EngineAt, Refused>
    /** This device's signature of the page's `hello` to the door of a
     * host that is live at its door now; none for anything else. */
    readonly signed: (message: string) => Effect.Effect<string | undefined>
    /** Starts host `name` again at once when its engine is stopped there
     * or it is refused, and tries one that is away again at once, as the
     * Person asks; it fails for one not in `hosts.toml`. */
    readonly start: (name: string) => Effect.Effect<void, Refused>
    /** Goes to host `name` again at once while it is live, which pairs
     * this device there anew: the page's session there was ended as
     * revoked, as this device is another there now (ADR 0164). One that
     * is not live stays as it is.  */
    readonly pair: (name: string) => Effect.Effect<void>
    /** This machine woke from sleep: each host that is away, or in a go
     * begun before the sleep, is tried again at once, its door on the
     * tailnet first. A live, stopped or refused one stays as it is. */
    readonly woke: Effect.Effect<void>
    /** Adds `machine` to `hosts.toml`, as a `[[hosts]]` at its end, and
     * reaches it at once: its name made from `ssh` when it has none. The
     * entry written; it fails for one refused, or one whose name is
     * there already, or whose machine is at this address or another. */
    readonly add: (machine: {
      name?: string
      ssh: string
      banda?: string
    }) => Effect.Effect<HostEntry, Refused>
    /** What answers at `door`, an address a door is served at, by the
     * line a door says of itself: the machine's own name, as it says it,
     * and its host key; and this device's key and name, to ask there by
     * (ADR 0152, decision 1); or, for an invitation's link at a relay
     * that refuses this device, the relay's words and this device's key.
     * It fails for an address Banda takes for no door, one nothing
     * answers at, and what is not Banda's door. */
    readonly door: (
      door: string,
      hostKey?: string
    ) => Effect.Effect<DoorFound | RelayRefused, Refused>
    /** This device's signature of the page's `ask` at a door; none for
     * anything else. */
    readonly asked: (message: string) => Effect.Effect<string | undefined>
    /** Adds the machine at `door`, which let this device in as `device`
     * and proved `hostKey` to the page. At a door, `handed` hands it to
     * this device on its own machine's engine (`network.hand`; ADR 0164,
     * decision 8), and it is reached as a machine handed, with nothing
     * written to `hosts.toml`: its entry once it is reached. At a relay's
     * address, as a `[[hosts]]` with that `relay` alone, by `name`: the
     * entry written. It fails for a door refused, a machine another host
     * is, or one not reached by then. */
    readonly join: (
      machine: { door: string; hostKey: string; device: string; name: string },
      handed: Effect.Effect<void, Refused>
    ) => Effect.Effect<HostEntry, Refused>
    /** Takes the machines this device's own machine says it was handed
     * (`network.machines`; ADR 0152, decision 6; handed.ts), as a browser
     * does, and checks each as another machine's word: each
     * reached at its door as the device it is there, beside the hosts of
     * `hosts.toml`, which win where both name one machine. They are not
     * written to the file: handed none, they go. */
    readonly hand: (machines: readonly Machine[]) => Effect.Effect<void>
    /** Changes host `name`'s `ssh` or `banda` in `hosts.toml`, in place,
     * the rest as it was, and reaches it again; an empty `banda` is none.
     * One handed gets a row by its door that keeps them, its pairing
     * kept beside.
     * The entry written; it fails for a host not there, an address
     * refused, or one of a machine another host reaches. */
    readonly set: (
      name: string,
      change: { ssh?: string; banda?: string }
    ) => Effect.Effect<HostEntry, Refused>
    /** Keeps the `relay` host `name` says, or forgets it for `""`, but for
     * one reached by ssh (`relayKept`); and its `door` on the tailnet,
     * refused where it does not answer from here. */
    readonly learn: (
      name: string,
      roads: { door?: string; relay?: string }
    ) => Effect.Effect<void, Refused>
    /** Takes host `name` out of `hosts.toml`, the rest as it was, and ends
     * its ssh. One this machine's engine hands this device is let go of
     * there too, by `unhand` and its host key, as it would come back. */
    readonly remove: (
      name: string,
      unhand: (hostKey: string) => Effect.Effect<void, Refused>
    ) => Effect.Effect<void, Refused>
    /** What is at `ssh`, with `banda` or this build's own, starting
     * nothing there. */
    readonly test: (
      ssh: string,
      banda?: string
    ) => Effect.Effect<HostTest, Refused>
    /** Stops host `name`'s engine through its own `banda stop`, and holds
     * the host stopped until `start`, live or not: `working`, having
     * stopped nothing, while Agents work there, unless `force`. */
    readonly stop: (
      name: string,
      force: boolean
    ) => Effect.Effect<"stopped" | "working", Refused>
    /** The Hosts of the ssh config to suggest for Add (`suggestionsOf`). */
    readonly suggestions: Effect.Effect<string[]>
    /** Install: this build's engine put on the machine at `ssh`, where
     * Test found none, by `install.sh` there (ADR 0119, decision 8); each
     * line it says goes to `told` as it comes. The version in place and
     * its folder there. */
    readonly install: (
      ssh: string,
      told: (line: string) => void
    ) => Effect.Effect<{ version: string; path: string }, Refused>
    /** Cancel: ends the Install running at `ssh`, its ssh and so its
     * `install.sh` there, which leaves nothing half put in place. */
    readonly cancelInstall: (ssh: string) => Effect.Effect<void>
  }
>()("banda/Hosts") {
  /** The hosts of `file`, each run by ssh from `env`'s PATH, or the
   * window's; `sshConfig` is the ssh config the suggestions come from. */
  static readonly layer = (
    file: string,
    {
      env,
      times = TIMES,
      sshConfig = join(homedir(), ".ssh", "config"),
      install,
      key,
      proved,
    }: {
      env?: Record<string, string>
      times?: Times
      sshConfig?: string
      /** This build's `install.sh`, which Install runs there. */
      install?: string
      /** This device's key, by which it pairs at the other machines'
       * doors and signs its hello to each. */
      key?: DeviceKey
      /** The file of the host keys the machines proved (`provedBy`). */
      proved?: string
    } = {}
  ) =>
    Layer.effect(Hosts)(
      Effect.gen(function* () {
        const spawner = yield* ChildProcessSpawner.ChildProcessSpawner
        const program = yield* Program
        // This machine's engine, which dials by host key for this device.
        const engine = yield* OwnEngine
        const scope = yield* Effect.scope
        const all = yield* SubscriptionRef.make<readonly Kept[]>([])
        // The addresses `door` found in this run of main, and whether each
        // is a relay's: the page may reach a door's as it asks there, and
        // `join` takes only one found, as what it was. One is let go of
        // as it is joined.
        const found = new Map<string, boolean>()
        const own = yield* Effect.cached(
          program.path.pipe(
            Effect.flatMap(versionOf),
            Effect.map(ownOf),
            Effect.orElseSucceed(() => ({ build: null, version: null })),
            Effect.provideService(
              ChildProcessSpawner.ChildProcessSpawner,
              spawner
            )
          )
        )
        const script = yield* Effect.cached(
          Effect.sync(() => {
            try {
              return install === undefined
                ? undefined
                : readFileSync(install, "utf8")
            } catch {
              return undefined
            }
          })
        )
        const run: Run = {
          spawner,
          env,
          times,
          own,
          install: script,
          key: key?.public,
          proved,
          provedHere: {},
          reached: Effect.map(SubscriptionRef.get(all), (list) =>
            list.map(whereOf)
          ),
          dial: engine.dial,
          hold: engine.hold,
          again: engine.again,
          hand: engine.hand,
          device: engine.device,
          // Not waited for: the go that proved it goes on meanwhile.
          claimed: (hostKey) =>
            Effect.suspend(() =>
              handed.some((one) => one.handed?.hostKey === hostKey)
                ? Effect.asVoid(Effect.forkIn(rejoin, scope))
                : Effect.void
            ),
        }
        // The Installs running, by address, each with its Cancel.
        const installing = new Map<string, Deferred.Deferred<void>>()
        /** The hosts reached now, by name: each one's entry, and the fiber
         * that keeps it reached. */
        const reached = new Map<
          string,
          { entry: Listed; fiber: Fiber.Fiber<unknown> }
        >()
        /** The text of `hosts.toml` last applied; none before the first. */
        let applied: string | undefined
        /** The hosts of `hosts.toml` as last applied, and those handed to
         * this device (`hand`), by the names their machines say. */
        let fileHosts: readonly Listed[] = []
        let handed: readonly Listed[] = []
        /** What each host that is a machine handed was handed by, by its
         * name, as `joined` last made them: one of the file's too, as the
         * engine hands it whatever the file says. */
        let handedAs = new Map<string, Door>()
        /** Refuses the machine at `door`, or of `hostKey`, where a host is
         * it already: the file's, or one handed. */
        const notAdded = (door: string, hostKey: string) => {
          const already =
            addedAs(fileHosts, door, hostKey, run) ??
            [...handedAs].find(
              ([, at]) => at.door === door || at.hostKey === hostKey
            )?.[0]
          return already === undefined
            ? Effect.void
            : Effect.fail(
                new Refused({
                  message: `That machine is added already: it is ${already}.`,
                })
              )
        }
        /** The hosts to reach (`joinedOf`), and what each handed was
         * handed by, kept. */
        const joined = (): Listed[] => {
          const made = joinedOf(fileHosts, handed, run)
          handedAs = made.handedAs
          return made.hosts
        }
        /** One change of the hosts at a time: a read of `hosts.toml`, or a
         * write and its read. */
        const lock = yield* Semaphore.make(1)
        /** Host `name` as main keeps it now; none when it is not there. */
        const keptOf = (name: string) =>
          Effect.map(SubscriptionRef.get(all), (list) =>
            list.find((one) => one.name === name)
          )

        /** Keeps `host` reached, until the layer's scope closes or it goes
         * from `hosts.toml`; `stopped`, it first waits for the page to start
         * it, as the Person stopped its engine. */
        const reach = (host: Listed, stopped = false, quick = false) =>
          Effect.gen(function* () {
            const change = (to: (one: Kept) => Kept) =>
              SubscriptionRef.update(all, (list) =>
                list.map((one) => (one.name === host.name ? to(one) : one))
              )
            const tell: Tell = {
              set: (link, address) =>
                change((one) => ({ ...one, link, address })),
              begin: (next, link = { state: "connecting" }) =>
                change((one) => ({
                  name: one.name,
                  ssh: one.ssh,
                  door: one.door,
                  banda: one.banda,
                  relay: one.relay,
                  link,
                  go: one.go + 1,
                  next,
                })),
            }
            // Shown stopped before its fiber runs, so `start` finds its wait.
            const held = stopped ? yield* Deferred.make<void>() : undefined
            if (held) yield* tell.begin(held, { state: "stopped" })
            const fiber = yield* Effect.forkIn(
              keep(host, tell, run, held, quick),
              scope
            )
            reached.set(host.name, { entry: host, fiber })
          })

        /** Holds `host` stopped, as Stop Banda stopped its engine there: a
         * go that is on ends, its ssh with it, and none starts until the
         * page asks. A live host's door would say so in a few seconds;
         * an away or refused one would start the engine again at its next
         * try. Nothing, when `host` went from `hosts.toml` or changed
         * meanwhile. */
        const hold = (host: Listed) =>
          Effect.gen(function* () {
            const one = reached.get(host.name)
            if (one?.entry !== host) return
            if ((yield* keptOf(host.name))?.link.state === "stopped") return
            yield* Fiber.interrupt(one.fiber)
            yield* reach(host, true)
          })

        /** Makes the hosts reached `hosts`, in their order: a host that
         * went has its ssh ended, and one that changed is reached anew,
         * without the address it had. */
        const apply = (hosts: readonly Listed[]) =>
          Effect.gen(function* () {
            const changes = diffOf(
              [...reached.values()].map(({ entry }) => entry),
              hosts
            )
            const ended = [...changes.removed, ...changes.changed]
            // Together, as each waits for its ssh to end.
            yield* Fiber.interruptAll(
              ended.map((name) => reached.get(name)!.fiber)
            )
            for (const name of ended) reached.delete(name)
            yield* SubscriptionRef.update(all, (before) =>
              hosts.map(({ name, ssh, door, banda, relay }): Kept => {
                const was = before.find((one) => one.name === name)
                return was && reached.has(name)
                  ? was
                  : {
                      name,
                      ssh,
                      door,
                      banda,
                      relay,
                      link: { state: "connecting" },
                      go: was?.go ?? 0,
                    }
              })
            )
            for (const host of hosts)
              if (!reached.has(host.name)) yield* reach(host)
            return changes
          })

        /** Reads `hosts.toml` and applies it when it changed. A file that
         * is not TOML, as one saved half-written, or that cannot be read
         * leaves the hosts as they are, once they were read. */
        const reread = Effect.gen(function* () {
          const read = textOf(file)
          if ("text" in read && read.text === applied) return
          const first = applied === undefined
          const table = "text" in read ? tableOf(read.text) : read.why
          if (typeof table === "string" && !first)
            return yield* Console.error(
              `banda: ${file}: ${table}; the hosts stay as they were`
            )
          applied = "text" in read ? read.text : ""
          const { hosts, refused } =
            typeof table === "string"
              ? { hosts: [], refused: [table] }
              : hostsIn(table)
          for (const why of refused)
            yield* Console.error(`banda: ${file}: ${why}`)
          fileHosts = hosts
          const { added, removed, changed } = yield* apply(joined())
          if (first) return
          for (const [names, words] of [
            [added, "is added; Banda reaches it"],
            [removed, "is taken out; its ssh ends"],
            [changed, "changed; Banda reaches it again"],
          ] as const)
            for (const name of names)
              yield* Console.info(`banda: ${file}: ${name} ${words}`)
        })
        yield* lock.withPermit(reread)
        yield* Effect.forkScoped(
          changesOf(file).pipe(
            Stream.debounce(SETTLE),
            Stream.runForEach(() => lock.withPermit(reread)),
            // A watch that failed hears nothing more: a last read, and the
            // log says so.
            Effect.catch((error) =>
              Console.error(
                `banda: ${file}: Banda no longer sees it change (${String(error)}); restart Banda after a change`
              ).pipe(Effect.andThen(lock.withPermit(reread)))
            )
          )
        )

        /** Changes `hosts.toml` as `edit` makes its text (`rewrite`), its
         * mode kept, then reads it as any change; gives what `edit` says
         * of it. */
        const change = <A>(
          edit: (text: string) => { text: string; value: A } | { why: string }
        ) =>
          lock.withPermit(
            Effect.suspend(() => {
              const done = rewrite(file, edit)
              return "why" in done
                ? Effect.fail(new Refused({ message: done.why }))
                : Effect.as(reread, done.value)
            })
          )

        /** The hosts reached again, as `hosts.toml` and the machines
         * handed are now. */
        const rejoin = lock.withPermit(Effect.suspend(() => apply(joined())))

        /** Whether host `name` is one of `hosts.toml`'s. */
        const inFile = (name: string) =>
          fileHosts.some((one) => one.name === name)
        /** What host `name` was handed by, where its machine's engine
         * hands it: a row of the file or none. */
        const handedOf = (name: string) => handedAs.get(name)

        const seen = (list: readonly Kept[]): HostState[] => {
          // The host key each proved, by what it goes by.
          const proved = Object.fromEntries(
            Object.entries(provedKept(run)).map(([key, at]) => [at, key])
          )
          return list.map((kept) => {
            const { name, ssh, door, banda, relay, link } = kept
            const by = handedOf(name)
            const hostKey = by?.hostKey ?? proved[whereOf(kept)]
            return {
              name,
              ...(ssh !== undefined && { ssh }),
              ...(door !== undefined && { door }),
              ...(banda !== undefined && { banda }),
              ...(relay !== undefined && { relay }),
              ...(hostKey !== undefined && { hostKey }),
              ...(by !== undefined && { handed: true as const }),
              ...link,
            }
          })
        }
        /** Host `name` as it is now, and its next go started at once when
         * it waits in one of `states`. */
        const wake = (name: string, states: Link["state"][]) =>
          Effect.gen(function* () {
            const kept = yield* keptOf(name)
            if (!kept) return yield* noHost(name)
            if (kept.next && states.includes(kept.link.state))
              yield* Deferred.succeed(kept.next, undefined)
            return kept
          })
        /** Tries host `name` again at once, its door on the tailnet first,
         * when it is in one of `states`: the go or the wait it is in ends,
         * and its waits are short again. */
        const again = (name: string, states: Link["state"][]) =>
          Effect.gen(function* () {
            const one = reached.get(name)
            const state = (yield* keptOf(name))?.link.state
            if (!one || !state || !states.includes(state)) return
            yield* Fiber.interrupt(one.fiber)
            yield* reach(one.entry, false, true)
          })
        /** Where host `name`'s engine listens once it does, or the refusal
         * of a go later than `past`. */
        const listening = (name: string, past: number) =>
          Effect.gen(function* () {
            const found = yield* SubscriptionRef.changes(all).pipe(
              Stream.map((list) => list.find((one) => one.name === name)),
              Stream.filter(
                (one) =>
                  one === undefined ||
                  one.address !== undefined ||
                  (one.link.state === "refused" && one.go > past)
              ),
              Stream.runHead
            )
            const one = Option.getOrUndefined(found)
            if (one?.address) return one.address
            if (one?.link.state !== "refused") return yield* noHost(name)
            return yield* new Refused({
              message: `${name}: ${one.link.why}`,
            })
          })
        return {
          current: Effect.map(SubscriptionRef.get(all), seen),
          changes: SubscriptionRef.changes(all).pipe(Stream.map(seen)),
          doors: Effect.map(SubscriptionRef.get(all), (list) =>
            doorHosts([
              ...list.map((one) => one.address?.url),
              ...[...found]
                .filter(([, relayed]) => !relayed)
                .map(([door]) => doorSocket(door)),
            ])
          ),
          address: (name: string) =>
            Effect.flatMap(wake(name, ["refused"]), (kept) =>
              // A refusal from the go that was asked past does not count.
              listening(name, kept.link.state === "refused" ? kept.go : -1)
            ),
          addressNow: (name: string) =>
            Effect.map(keptOf(name), (one) => one?.address),
          addressWhenBack: (name: string) => listening(name, -1),
          signed: (message: string) =>
            Effect.map(SubscriptionRef.get(all), (list) =>
              key &&
              list.some(
                ({ address }) =>
                  address !== undefined &&
                  "door" in address &&
                  helloTo(message, address.door.hostKey)
              )
                ? key.sign(message)
                : undefined
            ),
          start: (name: string) =>
            Effect.flatMap(wake(name, ["stopped", "refused"]), (kept) =>
              // As it was when asked: one just woken is in its go already.
              kept.link.state === "away"
                ? lock.withPermit(again(name, ["away"]))
                : Effect.void
            ),
          pair: (name: string) => lock.withPermit(again(name, ["live"])),
          woke: lock.withPermit(
            Effect.gen(function* () {
              for (const name of [...reached.keys()])
                yield* again(name, ["away", "connecting"])
            })
          ),
          add: (machine) => change((text) => addOf(text, machine)),
          door: (door, invited) =>
            Effect.gen(function* () {
              const refuse = (message: string) => new Refused({ message })
              if (!key)
                return yield* refuse(
                  "A window served for development pairs with no machine."
                )
              // The host key an invitation's link names, where it does.
              const linked =
                invited !== undefined && HOST_KEY.test(invited)
                  ? invited
                  : undefined
              if (!isDoor(door) && !(linked && RELAY.test(door)))
                return yield* refuse(
                  "Banda reaches a machine at its door, an https address with no path, or through its relay by the link of its invitation."
                )
              // An invitation's link at a relay: this machine's engine
              // dials the key it names there (ADR 0177, decision 5).
              const answered = yield* answering(
                door,
                linked !== undefined,
                times.answer
              )
              let at = door
              let said = answered.line
              const { relayed } = answered
              if (relayed && linked !== undefined) {
                // Asked before the dial, which starts that machine's
                // connection anew, as a go would.
                const added = addedAs(fileHosts, door, linked, run)
                if (added)
                  return yield* refuse(
                    `That machine is added already: it is ${added} in hosts.toml.`
                  )
                const dialled = yield* run.dial(linked, door)
                if (dialled === undefined)
                  return yield* refuse(
                    `This machine's engine did not dial through ${door}.`
                  )
                // Its words, and this device's key as the relay's list
                // takes it, which the Person sends to whoever keeps it.
                if ("refused" in dialled)
                  return {
                    refused: dialled.refused,
                    key: Buffer.from(key.public, "base64url").toString("hex"),
                  }
                at = `http://127.0.0.1:${dialled.port}`
                said = yield* lineAt(at, RELAY_WAIT)
              }
              const [, says, hostKey] = BANDA_LINE.exec(said ?? "") ?? []
              if (said === undefined)
                return yield* refuse(`Nothing answers at ${door}.`)
              // Another machine's word, cleaned as a Welcome's name is.
              const name = cleaned(says, 16)
              if (name === null || hostKey === undefined)
                return yield* refuse(
                  `What answers at ${door} is not the door of a Banda engine.`
                )
              // What iroh dialled is that key's alone, and an invitation
              // is its machine's: the door must say the key it names.
              if (linked !== undefined && hostKey !== linked)
                return yield* refuse(
                  `${name} is not the machine that made this invitation.`
                )
              // Said before this device asks there: an asking allowed, or
              // an invitation used, for a machine that is added already
              // would be spent on nothing.
              yield* notAdded(door, hostKey)
              found.set(door, relayed)
              return {
                name,
                hostKey,
                key: key.public,
                device: hostname(),
                ...(relayed ? { at } : {}),
              }
            }),
          asked: (message: string) =>
            Effect.sync(() =>
              key && askBy(message, key.public) ? key.sign(message) : undefined
            ),
          join: ({ door, hostKey, device, name }, handed) =>
            Effect.gen(function* () {
              const refuse = (message: string) => new Refused({ message })
              if (!HOST_KEY.test(hostKey))
                return yield* refuse("That is no door and host key of Banda's.")
              if (!DEVICE.test(device))
                return yield* refuse("That is no device of a machine's.")
              yield* notAdded(door, hostKey)
              // A door or a relay as `door` found it: what answered there,
              // never what a probe now fails to hear.
              const relayed = found.get(door)
              if (relayed === undefined)
                return yield* refuse(
                  `Banda joins a machine where it asked first: ask at ${door} again.`
                )
              found.delete(door)
              if (relayed) {
                // Kept by its name, as it has no door: before the host
                // is, so its first go finds it.
                const named = nameFrom(name.toLowerCase(), fileHosts)
                doorsKept(run, {
                  [named]: { hostKey, device, build: null, version: null },
                })
                return yield* change((text) =>
                  addOf(text, { name: named, relay: door })
                )
              }
              // Heard first, so its coming is not missed.
              const listed = yield* SubscriptionRef.changes(all).pipe(
                Stream.map((now) =>
                  now.find((one) => handedOf(one.name)?.hostKey === hostKey)
                ),
                Stream.filter((one) => one !== undefined),
                Stream.runHead,
                Effect.forkScoped
              )
              yield* handed
              const one = yield* Fiber.join(listed).pipe(
                Effect.timeoutOption(times.answer),
                Effect.map(Option.flatten)
              )
              if (Option.isNone(one))
                return yield* refuse(
                  "This machine's engine kept it, but this window has not heard so yet. It shows once it does."
                )
              return { name: one.value.name, door }
            }).pipe(Effect.scoped),
          hand: (machines) =>
            Effect.suspend(() => {
              const now = handedFrom(machines)
              if (JSON.stringify(now) === JSON.stringify(handed))
                return Effect.void
              handed = now
              return Effect.asVoid(rejoin)
            }),
          set: (name, to) =>
            Effect.suspend(() => {
              const at = handedOf(name)
              const door = at?.door
              if (inFile(name) || at === undefined || door === undefined)
                return change((text) => setOf(text, name, to))
              // One handed keeps its ssh settings in a row of the file, by
              // its door, and its pairing with it, so the row is reached
              // before its engine hands it, and after.
              doorsKept(run, { [door]: at })
              return change((text) =>
                addOf(text, {
                  name,
                  door,
                  banda: to.banda,
                  ...(to.ssh ? { ssh: to.ssh } : {}),
                })
              )
            }),
          learn: (name, { door, relay }) =>
            Effect.gen(function* () {
              const entry = reached.get(name)?.entry
              if (entry && relay !== undefined) relayKept(entry, relay, run)
              if (door !== undefined) {
                // Only a door that answers from here with the key this
                // device was paired by, so a go never waits on one it
                // cannot reach.
                const kept = doorsKept(run)[name]
                const socket = isDoor(door) ? doorSocket(door) : undefined
                const answers =
                  kept !== undefined &&
                  socket !== undefined &&
                  (yield* doorAnswers(socket, kept.hostKey, times.door))
                if (!answers)
                  return yield* new Refused({
                    message: `${name} does not answer at ${door} from this device.`,
                  })
                if (kept.door !== door)
                  doorsKept(run, { [name]: { ...kept, door } })
              }
              // What it learned, the engine that holds it learns too, with
              // no wait on it.
              if (entry) yield* Effect.forkIn(toHold(entry, run), scope)
            }),
          remove: (name, unhand) =>
            Effect.gen(function* () {
              const by = handedOf(name)
              if (!by || inFile(name))
                yield* change((text) => {
                  const removed = removedFrom(text, name)
                  return "why" in removed
                    ? removed
                    : { text: removed.text, value: undefined }
                })
              if (by) yield* unhand(by.hostKey)
            }),
          test: (ssh, banda) =>
            Effect.suspend(() => {
              const why = addressRefusal(ssh, banda)
              return why
                ? Effect.fail(new Refused({ message: why }))
                : probe({ name: ssh, ssh, banda }, run)
            }),
          install: (ssh, told) =>
            Effect.gen(function* () {
              const why =
                addressRefusal(ssh, undefined) ??
                (installing.has(ssh)
                  ? `Banda is being installed on ${ssh} already`
                  : undefined)
              if (why) return yield* Effect.fail(new Refused({ message: why }))
              const cancel = yield* Deferred.make<void>()
              installing.set(ssh, cancel)
              const cancelled = Deferred.await(cancel).pipe(
                Effect.andThen(
                  Effect.fail(new Refused({ message: "Install was cancelled" }))
                )
              )
              // Ended, the ssh ends too, and with it install.sh there.
              return yield* installThere({ name: ssh, ssh }, run, told).pipe(
                Effect.raceFirst(cancelled),
                Effect.ensuring(Effect.sync(() => installing.delete(ssh)))
              )
            }),
          cancelInstall: (ssh) =>
            Effect.suspend(() => {
              const cancel = installing.get(ssh)
              return cancel
                ? Deferred.succeed(cancel, undefined).pipe(Effect.asVoid)
                : Effect.void
            }),
          stop: (name, force) =>
            Effect.gen(function* () {
              const host = reached.get(name)?.entry
              if (!host) return yield* noHost(name)
              // Only ssh stops and starts an engine there.
              const { ssh } = host
              if (ssh === undefined)
                return yield* new Refused({
                  message: `${name} is reached at its door alone: add its ssh address to stop Banda there.`,
                })
              const done = yield* stopThere({ ...host, ssh }, force, run)
              if (done === "stopped") yield* lock.withPermit(hold(host))
              return done
            }),
          suggestions: Effect.sync(() => {
            const read = textOf(sshConfig)
            return "why" in read
              ? []
              : suggestionsOf(
                  read.text,
                  [...reached.values()].map(({ entry }) => entry)
                )
          }),
        }
      })
    )
}

/** Banda's words for a host `name` it does not have. */
const noHostWords = (name: string) =>
  `There is no host ${JSON.stringify(name)} in hosts.toml.`
const noHost = (name: string) => new Refused({ message: noHostWords(name) })

/** The mode of `file`, to keep as it is written anew; none when it is not
 * there. */
function modeOf(file: string): number | undefined {
  try {
    return statSync(file).mode & 0o777
  } catch {
    return undefined
  }
}

/** Each time something may have changed `file`, as its folder's watch
 * says: a write, a rename over it, its removal; and once as the watch
 * begins, so a change since the first read is seen too. The folder is
 * made when it is not there, so a file made later is seen. A folder that
 * cannot be watched leaves the file as it was read, and says so; a watch
 * that fails later ends the stream with its error. */
const changesOf = (file: string) =>
  Stream.callback<void, Error>((queue) => {
    const folder = dirname(file)
    const name = basename(file)
    const changed = () => Queue.offerUnsafe(queue, undefined)
    return Effect.acquireRelease(
      Effect.try(() => {
        mkdirSync(folder, { recursive: true })
        const watcher = watch(folder, { persistent: false }, (_, which) => {
          if (which === null || which === name) changed()
        }).on("error", (error) =>
          Queue.failCauseUnsafe(queue, Cause.fail(error))
        )
        changed()
        return watcher
      }),
      (watcher) => Effect.sync(() => watcher.close())
    ).pipe(
      Effect.catch((error) =>
        Console.error(
          `banda: ${file}: Banda does not see it change (${String(error.cause)}); restart Banda after a change`
        )
      )
    )
  })

/** How long the first answer through a relay may take: the engine dials
 * the machine first. */
export const RELAY_WAIT = 15_000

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
