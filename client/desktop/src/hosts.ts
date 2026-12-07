/**
 * Other machines' engines, as the window reaches them over ssh (ADR 0081,
 * decision 4: the `ssh` route). `hosts.toml`, in the config folder, names
 * each host; only main reads it, and writes it as the page adds, changes
 * or takes out a host, its comments, its other hosts and a hand edit made
 * meanwhile kept (`rewrite`). It applies as it changes
 * (ADR 0095, decision 9): a host that comes is reached, one that goes has
 * its ssh ended, and one whose `ssh` or `banda` changed is reached again.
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
 * and says to update it. Where that machine serves its door on the
 * tailnet and it answers there, no forward runs: the page reaches the door
 * itself (`direct`), and after a go that was live that door is asked
 * before any ssh, as when this machine wakes. Through the forward, only
 * once that ssh itself listens on the port, never another program that
 * took it first, and the door answers there with its host key. A live
 * machine is one whose door answers: asked every few seconds, it is away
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
 *
 * Test asks what is at an address and starts nothing there (#837): what
 * the machine is and its own name and icon, the `banda` found and its
 * build, and whether its engine runs, as `banda status` says. Stop Banda
 * there is that machine's own `banda stop`.
 */
import { createConnection, createServer, type AddressInfo } from "node:net"
import {
  mkdirSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  statSync,
  watch,
} from "node:fs"
import { homedir, hostname } from "node:os"
import { basename, dirname, join } from "node:path"
import { type MachineIcon, type Named, PROTOCOL } from "@banda/contract"
import { Refused, writeWhole, writeWholeIf } from "@banda/desktop-kit"
import type {
  DoorFound,
  EngineAt,
  HostEntry,
  HostState,
  HostTest,
} from "@banda/core"
import { parse } from "smol-toml"
import { askBy, type DeviceKey, helloTo, ORIGIN } from "./key"
import {
  Cause,
  Clock,
  Console,
  Context,
  Deferred,
  Effect,
  Fiber,
  Layer,
  Option,
  Queue,
  Schema,
  Semaphore,
  Stream,
  SubscriptionRef,
} from "effect"
import { ChildProcess, ChildProcessSpawner } from "effect/process"
import type { Handed } from "./bridge"
import { channel, CHANNELS } from "./channel"
import { command } from "./child"
import { Program, SAID, versionOf } from "./program"

/** One host of `hosts.toml` that ssh reaches: this device's key for it,
 * where ssh goes, and the `banda` it runs there, or none to find this
 * build's own there. The shape stays for `banda --host` (ADR 0081,
 * decision 13). */
type Entry = HostEntry & { ssh: string }

/** Any host of `hosts.toml`: one ssh reaches, or one joined at its door
 * (ADR 0152, decision 2), which has a `door` and no `ssh`. A machine this
 * device was handed (`Hosts.hand`) is one too, not the file's: it has
 * what this device is at its door, in memory alone. */
type Listed = HostEntry & { readonly handed?: Door }

/** What a host's kept records go by, its host key and its door: its ssh
 * address, or its door where it has none. */
const whereOf = (host: Listed) => host.ssh ?? host.door ?? host.name

/** What this device keeps of `host`'s door: what it was handed, or what
 * it keeps under what the host goes by, or under its door, as it was
 * joined there before it got an ssh address. */
const doorKept = (host: Listed, run: Run): Door | undefined => {
  if (host.handed) return host.handed
  const kept = doorsKept(run)
  return (
    kept[whereOf(host)] ??
    (host.door === undefined ? undefined : kept[host.door])
  )
}

/** A door's address with no scheme, as a name is made from it. */
const withoutScheme = (door: string) => door.replace(/^https?:\/\//, "")

/** A host's name: plain, and none of the names Banda keeps for its own. */
const NAME = /^[a-z0-9-]+$/
const KEPT = new Set(["local", "this"])
/** Where ssh goes: a Host of the ssh config, `user@machine` or an
 * `ssh://` link, in characters no shell takes for its own, should a
 * `ProxyCommand` hand it one; not an option. */
const DESTINATION = /^(?!-)[A-Za-z0-9._@:[\]/-]+$/
/** Where a door is served: an `https` address with no path, under
 * `ts.net`, as the page's policy lets it reach a door (os-window/page.ts);
 * or this machine's own loopback, as a test's. */
const DOOR =
  /^(?:https:\/\/[a-z0-9](?:[a-z0-9.-]*[a-z0-9])?\.ts\.net(?::\d{1,5})?|http:\/\/127\.0\.0\.1:\d{1,5})$/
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
      const { name, ssh, door, banda } = entry as Record<string, string>
      hosts.push({ name: name!, ssh, door, banda })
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
  const { name, ssh, banda, door } = entry as Record<string, unknown>
  if (typeof name !== "string" || !NAME.test(name))
    return "`name` is not lowercase letters, digits and -"
  if (KEPT.has(name)) return `\`name\` ${JSON.stringify(name)} is Banda's own`
  if (taken.some((one) => one.name === name))
    return `\`name\` ${JSON.stringify(name)} is taken by an earlier host`
  return addressRefusal(ssh, banda, door)
}

/** Why `ssh`, `banda` and `door` are no good; none when they are. A host
 * has an `ssh` or a `door`, or both. */
function addressRefusal(
  ssh: unknown,
  banda: unknown,
  door?: unknown
): string | undefined {
  if (
    (ssh !== undefined || door === undefined) &&
    (typeof ssh !== "string" || !DESTINATION.test(ssh))
  )
    return "`ssh` is not letters, digits and . _ @ : [ ] / -, not starting with -"
  if (door !== undefined && (typeof door !== "string" || !DOOR.test(door)))
    return "`door` is not an https address under ts.net, with no path"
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

/** The machine an ssh destination names, as its config's Host or
 * HostName would: no `ssh://`, user, port or brackets, in lowercase. A
 * bare address with two `:` or more is an IPv6 one, whole. */
const machineOf = (ssh: string) => {
  const link = ssh.startsWith("ssh://")
  const rest = link ? ssh.slice("ssh://".length) : ssh
  const host = rest.slice(rest.lastIndexOf("@") + 1)
  const bracketed = /^\[([^\]]*)\]/.exec(host)?.[1]
  const bare = !link && /:.*:/.test(host)
  return (bracketed ?? (bare ? host : host.split(/[:/]/)[0]!)).toLowerCase()
}

/** A name for a new host, made from its address `ssh` (ADR 0095,
 * decision 9): its machine's, to its first dot unless it is an address of
 * numbers, in the letters a name takes, and numbered past the names
 * `taken` and Banda's own. */
export function nameFrom(
  ssh: string,
  taken: readonly { name?: unknown }[]
): string {
  const machine = machineOf(ssh)
  const word = /^[\d.]+$|:/.test(machine) ? machine : machine.split(".")[0]!
  const base =
    word
      .replace(/[^a-z0-9-]+/g, "-")
      .slice(0, 32)
      .replace(/^-+|-+$/g, "") || "machine"
  const names = new Set([...KEPT, ...taken.map(({ name }) => name)])
  let named = base
  for (let next = 2; names.has(named); next++) named = `${base}-${next}`
  return named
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
  machine: { name?: string; ssh?: string; door?: string; banda?: string }
): { text: string; value: Listed } | { why: string } {
  const taken = tablesIn(tableOf(text))
  const at =
    machine.ssh ??
    (machine.door === undefined ? "" : withoutScheme(machine.door))
  const entry: Listed = {
    name: machine.name || nameFrom(at, taken),
    ...(machine.ssh === undefined ? {} : { ssh: machine.ssh }),
    ...(machine.door === undefined ? {} : { door: machine.door }),
    ...(machine.banda ? { banda: machine.banda } : {}),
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
const cleaned = (said: unknown, most: number) => {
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

/** How long Stop Banda waits for the engine there to stop: as long as
 * `banda stop` waits, and the link. */
const STOP_WAIT = 60_000
/** How long `hosts.toml` is left alone after a change before it is read,
 * as an editor may write it in steps. */
const SETTLE = 300

/** How many ports the forward tries, as another program may take the one
 * picked before ssh listens on it. */
const PORT_TRIES = 3
/** How many lines from ssh the log takes from a host in a minute. */
const LINES_A_MINUTE = 20

/** A host's state without its entry, as the page sees it. */
type Without<T> = T extends unknown ? Omit<T, "name" | "ssh" | "banda"> : never
type Link = Without<HostState>

/** A host as main keeps it: its entry, which the page's Settings show
 * and change, its state, its address while live, which go at it this is,
 * and what starts the next go at once while it is stopped or refused. */
type Kept = {
  readonly name: string
  readonly ssh?: string
  readonly door?: string
  readonly banda?: string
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

/** How one go at a host ended, and whether it was live meanwhile. */
type Ended = (
  | { state: "away"; why: string }
  | { state: "stopped" }
  | { state: "refused"; why: string }
) & { live?: boolean }

const away = (why: string): Ended => ({ state: "away", why })

/** How the page sees a go's end. */
const linkOf = (ended: Ended): Link =>
  ended.state === "stopped"
    ? { state: "stopped" }
    : { state: ended.state, why: ended.why }

/** Other machines' engines (the module's words). */
export class Hosts extends Context.Service<
  Hosts,
  {
    /** Each host of `hosts.toml`, as it is now, with its entry there. */
    readonly current: Effect.Effect<HostState[]>
    /** The hosts, now and each time one changes. */
    readonly changes: Stream.Stream<HostState[]>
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
     * (ADR 0152, decision 1). It fails for an address Banda takes for no
     * door, one nothing answers at, and what is not Banda's door. */
    readonly door: (door: string) => Effect.Effect<DoorFound, Refused>
    /** This device's signature of the page's `ask` at a door; none for
     * anything else. */
    readonly asked: (message: string) => Effect.Effect<string | undefined>
    /** Adds the machine at `door`, which let this device in as `device`
     * and proved `hostKey` to the page, as a `[[hosts]]` with a `door`
     * and no `ssh`, and reaches it there at once. The entry written; it
     * fails for a door refused, and for a machine another host is. */
    readonly join: (machine: {
      door: string
      hostKey: string
      device: string
    }) => Effect.Effect<HostEntry, Refused>
    /** Takes the machines this device's own machine says it was handed
     * (`devices.machines`; ADR 0152, decision 6), as a browser does: each
     * reached at its door as the device it is there, beside the hosts of
     * `hosts.toml`, which win where both name one machine. They are not
     * written to the file: handed none, they go. */
    readonly hand: (machines: readonly Handed[]) => Effect.Effect<void>
    /** Changes host `name`'s `ssh` or `banda` in `hosts.toml`, in place,
     * the rest as it was, and reaches it again; an empty `banda` is none.
     * The entry written; it fails for a host not there, an address
     * refused, or one of a machine another host reaches. */
    readonly set: (
      name: string,
      change: { ssh?: string; banda?: string }
    ) => Effect.Effect<HostEntry, Refused>
    /** Takes host `name` out of `hosts.toml`, the rest as it was, and ends
     * its ssh. */
    readonly remove: (name: string) => Effect.Effect<void, Refused>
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
        const scope = yield* Effect.scope
        const all = yield* SubscriptionRef.make<readonly Kept[]>([])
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
        /** The file's host that is the machine at `door`, or the one that
         * proved `hostKey`, by its name; none where none of the file's is.
         * One machine is one host: a key another host proved is that
         * machine, by another address. */
        const addedAs = (
          door: string,
          hostKey: string,
          proved = provedKept(run)
        ) => {
          const holder = proved[hostKey]
          return fileHosts.find(
            (one) =>
              one.door === door ||
              (holder !== undefined && whereOf(one) === holder)
          )?.name
        }
        /** The hosts to reach: the file's, then each handed one that is
         * none of them, by its door or by the host key one of them
         * proved, by a name none of them has. */
        const joined = (): Listed[] => {
          if (handed.length === 0) return [...fileHosts]
          const proved = provedKept(run)
          const taken: { name?: unknown }[] = [...fileHosts]
          const more = handed.flatMap((one) => {
            const { name, door = "", handed: at } = one
            if (addedAs(door, at?.hostKey ?? "", proved)) return []
            const free = !taken.some((other) => other.name === name)
            const as = free ? name : nameFrom(withoutScheme(door), taken)
            taken.push({ name: as })
            return [{ ...one, name: as }]
          })
          return [...fileHosts, ...more]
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
              hosts.map(({ name, ssh, door, banda }): Kept => {
                const was = before.find((one) => one.name === name)
                return was && reached.has(name)
                  ? was
                  : {
                      name,
                      ssh,
                      door,
                      banda,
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

        /** Refuses a change of host `name` where it is handed, not one of
         * `hosts.toml`'s: only the file's are the Person's to change. */
        const onlyFiles = (name: string) =>
          Effect.suspend(() =>
            reached.get(name)?.entry.handed === undefined
              ? Effect.void
              : Effect.fail(
                  new Refused({
                    message: `${name} is a machine another window let this device in on: it is not in hosts.toml. Add it at its door to keep it.`,
                  })
                )
          )

        const seen = (list: readonly Kept[]): HostState[] => {
          // The host key each proved, by what it goes by.
          const proved = Object.fromEntries(
            Object.entries(provedKept(run)).map(([key, at]) => [at, key])
          )
          return list.map((kept) => {
            const { name, ssh, door, banda, link } = kept
            const hostKey =
              reached.get(name)?.entry.handed?.hostKey ?? proved[whereOf(kept)]
            return {
              name,
              ...(ssh !== undefined && { ssh }),
              ...(door !== undefined && { door }),
              ...(banda !== undefined && { banda }),
              ...(hostKey !== undefined && { hostKey }),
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
          door: (door) =>
            Effect.gen(function* () {
              const refuse = (message: string) => new Refused({ message })
              if (!key)
                return yield* refuse(
                  "A window served for development pairs with no machine."
                )
              if (!DOOR.test(door))
                return yield* refuse(
                  "Banda reaches a door on your tailnet: an https address under ts.net, with no path."
                )
              const said = yield* lineAt(door, times.answer)
              const [, says, hostKey] =
                /^Banda on (.{1,64}) · ([\w-]{43})\s*$/u.exec(said ?? "") ?? []
              if (said === undefined)
                return yield* refuse(`Nothing answers at ${door}.`)
              // Another machine's word, cleaned as a Welcome's name is.
              const name = cleaned(says, 16)
              if (name === null || hostKey === undefined)
                return yield* refuse(
                  `What answers at ${door} is not the door of a Banda engine.`
                )
              // Said before this device asks there: an asking allowed, or
              // an invitation used, for a machine that is added already
              // would be spent on nothing.
              const already = addedAs(door, hostKey)
              if (already)
                return yield* refuse(
                  `That machine is added already: it is ${already} in hosts.toml.`
                )
              return { name, hostKey, key: key.public, device: hostname() }
            }),
          asked: (message: string) =>
            Effect.sync(() =>
              key && askBy(message, key.public) ? key.sign(message) : undefined
            ),
          join: ({ door, hostKey, device }) =>
            Effect.gen(function* () {
              const refuse = (message: string) => new Refused({ message })
              if (!DOOR.test(door) || !HOST_KEY.test(hostKey))
                return yield* refuse("That is no door and host key of Banda's.")
              if (!DEVICE.test(device))
                return yield* refuse("That is no device of a machine's.")
              const already = addedAs(door, hostKey)
              if (already)
                return yield* refuse(
                  `That machine is added already: it is ${already} in hosts.toml.`
                )
              // Kept before the host is, so its first go finds it.
              doorsKept(run, {
                [door]: { hostKey, device, build: null, version: null, door },
              })
              return yield* change((text) => addOf(text, { door }))
            }),
          hand: (machines) =>
            Effect.suspend(() => {
              const now: Listed[] = []
              for (const { name, door, host_key, device } of machines) {
                // Another machine's word: only what Banda takes, and one
                // machine once, by its host key, as a browser takes it.
                if (
                  !DOOR.test(door) ||
                  !HOST_KEY.test(host_key) ||
                  !DEVICE.test(device) ||
                  now.some((one) => one.handed?.hostKey === host_key)
                )
                  continue
                now.push({
                  // By the name its machine says; `joined` gives another
                  // where that is taken.
                  name:
                    NAME.test(name) && !KEPT.has(name)
                      ? name
                      : nameFrom(withoutScheme(door), []),
                  door,
                  handed: {
                    hostKey: host_key,
                    device,
                    build: null,
                    version: null,
                    door,
                  },
                })
              }
              if (JSON.stringify(now) === JSON.stringify(handed))
                return Effect.void
              handed = now
              return Effect.asVoid(rejoin)
            }),
          set: (name, to) =>
            Effect.flatMap(onlyFiles(name), () =>
              change((text) => setOf(text, name, to))
            ),
          remove: (name) =>
            Effect.flatMap(onlyFiles(name), () =>
              Effect.asVoid(
                change((text) => {
                  const removed = removedFrom(text, name)
                  return "why" in removed
                    ? removed
                    : { text: removed.text, value: undefined }
                })
              )
            ),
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

/** How a go tells the host's state: `set` it, or `begin` a go, which
 * `next` ends the wait before, as `link` (connecting, or stopped for the
 * wait before the first go). */
type Tell = {
  readonly set: (link: Link, address?: EngineAt) => Effect.Effect<void>
  readonly begin: (
    next: Deferred.Deferred<void>,
    link?: Link
  ) => Effect.Effect<void>
}

type Run = {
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
}

/** Keeps `host` reached for good: a go, and after one that ended, another
 * once the wait its end calls for is over. A host stopped there waits for
 * the page to ask (`start`): Banda never starts an engine the Person
 * stopped. With `held`, it waits so before its first go, as Stop Banda
 * stopped it. A refused one is tried again after a long wait, or as the
 * page asks. */
const keep = (
  host: Listed,
  tell: Tell,
  run: Run,
  held?: Deferred.Deferred<void>,
  first = false
) =>
  host.ssh === undefined
    ? keepAtDoor(host, tell, run)
    : keepBySsh({ ...host, ssh: host.ssh }, tell, run, held, first)

/** Keeps `host`, which was joined at its door and has no ssh (ADR 0152,
 * decision 2), reached there: live while its door answers, away while it
 * does not, and asked again after a wait, or at once as the page asks.
 * It starts nothing there: only ssh does. One this device keeps no
 * pairing with is refused, in words that say to add it again. */
const keepAtDoor = (host: Listed, { set, begin }: Tell, run: Run) =>
  Effect.gen(function* () {
    const { times } = run
    let wait = times.first
    while (true) {
      const next = yield* Deferred.make<void>()
      yield* begin(next)
      const kept = doorKept(host, run)
      const refused = (why: string): Ended => ({ state: "refused", why })
      // What no asking again changes is refused, and waits as long.
      const ended: Ended | undefined =
        run.key === undefined
          ? refused("a window served for development pairs with no machine")
          : kept === undefined
            ? refused(
                "this device keeps no pairing with it: remove it and add it again"
              )
            : !(yield* provedBy(host, kept.hostKey, run))
              ? refused("it says the host key that another machine proved")
              : yield* Effect.scoped(direct(host, set, run))
      const end = ended ?? away("its door on the tailnet does not answer")
      if (!ended?.live) yield* set(linkOf(end))
      if (ended?.live || end.state === "refused") wait = times.first
      const pause = end.state === "refused" ? times.refused : wait
      yield* Console.error(
        `banda: ${host.name} is ${end.state}${"why" in end ? ` (${end.why})` : ""}; Banda asks its door again in ${pause} ms, or when asked`
      )
      yield* Effect.raceFirst(Effect.sleep(pause), Deferred.await(next))
      if (end.state !== "refused") wait = Math.min(wait * 2, times.longest)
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
  start = false
) =>
  Effect.gen(function* () {
    const { times } = run
    if (quick) {
      const ended = yield* direct(host, set, run)
      if (ended) return ended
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
    const tailnet = yield* direct(host, set, run)
    if (tailnet) return tailnet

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
    )
  )

/** Ends, as away for `why`, once what `answers` asks answered nothing
 * twice in a row, asked every `every` ms. */
const silent = (answers: Effect.Effect<boolean>, every: number, why: string) =>
  Effect.gen(function* () {
    for (let missed = 0; missed < 2;) {
      yield* Effect.sleep(every)
      missed = (yield* answers) ? 0 : missed + 1
    }
    return away(why)
  })

/** What this device keeps of a machine it paired at, by its address, to
 * reach its door on the tailnet: the host key it proved, the device this
 * one is there, its build as its last go over ssh said it, and where its
 * door is served, once it said. */
type Door = {
  hostKey: string
  device: string
  build: string | null
  version: string | null
  door?: string
}

/** Those kept for a run of main with no file. */
let doorsHere: Record<string, Door> = {}

/** The doors kept, in `host-doors.json` beside the host keys; with
 * `more`, kept with those too. A file that does not read is none. */
const doorsKept = (run: Run, more?: Record<string, Door>) => {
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
      const door = listed.ok.doors.find((one) =>
        /^https?:\/\/[^/]+\/?$/.test(one)
      )
      if (kept && kept.door !== door)
        doorsKept(run, { [host.ssh]: { ...kept, door } })
    }),
    Effect.ignore
  )

/** Whether the door at `url` answers now as the page will ask it: a
 * WebSocket through the same pipe, whose first frame is a door's
 * challenge that says `hostKey`. Its signature is the page's to check,
 * as it holds the door to it; this only says the pipe carries the door. */
const doorAnswers = (url: string, hostKey: string, within: number) =>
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

/**
 * A go at `host` by its door on the tailnet (ADR 0124, decision 4), with
 * no forward: live while that door answers, with the page given its
 * address there, the device this one is and the host key to hold it to.
 * None where this device keeps no such door, another machine holds its
 * key, or it does not answer now: ssh goes on. It starts nothing there,
 * and says the build the last go over ssh said.
 */
const direct = (
  host: Listed,
  set: (link: Link, address?: EngineAt) => Effect.Effect<void>,
  run: Run
): Effect.Effect<Ended | undefined> =>
  Effect.gen(function* () {
    const kept = doorKept(host, run)
    if (run.key === undefined || kept?.door === undefined) return undefined
    const { door, hostKey, device, build, version } = kept
    if (!(yield* provedBy(host, hostKey, run))) return undefined
    const at = new URL("/ws", door)
    at.protocol = at.protocol === "https:" ? "wss:" : "ws:"
    const answers = doorAnswers(at.href, hostKey, run.times.door)
    if (!(yield* answers)) return undefined
    yield* set(
      { state: "live", build, version, own: yield* run.own, route: "tailnet" },
      { url: at.href, door: { device, hostKey } }
    )
    yield* Console.info(
      `banda: ${host.name} is live, at its door on the tailnet`
    )
    const end = yield* silent(
      answers,
      run.times.door,
      `${host.name}'s door on the tailnet stopped answering`
    )
    yield* set(linkOf(end))
    return { ...end, live: true } satisfies Ended
  })

/** A host key, as an engine says it: an Ed25519 key in base64url. */
const HOST_KEY = /^[\w-]{43}$/
/** A device's id at a machine, as its engine says it. */
const DEVICE = /^[\w-]{1,64}$/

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
const provedKept = (run: Run): Record<string, string> => {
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
 * for no page (`door_says` in the engine); none where nothing answers
 * `within` ms, or it answers something else. Only its first bytes are
 * read (`LINE_MOST`): it is another machine's word. */
const lineAt = (door: string, within: number) =>
  Effect.tryPromise(async () => {
    const answer = await fetch(`${door}/`, {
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
const probe = (host: Entry, run: Run): Effect.Effect<HostTest> =>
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
const installThere = (host: Entry, run: Run, told: (line: string) => void) =>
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
const stopThere = (host: Entry, force: boolean, run: Run) =>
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

/** Whether one of process `pid`'s files is the socket /proc/net/tcp says
 * listens on loopback port `port`. */
function heldOnLinux(pid: number, port: number): boolean {
  const at = `:${port.toString(16).toUpperCase().padStart(4, "0")}`
  try {
    const sockets = new Set(
      readFileSync("/proc/net/tcp", "utf8")
        .split("\n")
        .slice(1)
        .map((line) => line.trim().split(/\s+/))
        .filter(
          ([, local, , state]) =>
            state === "0A" &&
            (local === `0100007F${at}` || local === `7F000001${at}`)
        )
        .map((fields) => `socket:[${fields[9]}]`)
    )
    if (sockets.size === 0) return false
    return readdirSync(`/proc/${pid}/fd`).some((fd) => {
      try {
        return sockets.has(readlinkSync(`/proc/${pid}/fd/${fd}`))
      } catch {
        return false
      }
    })
  } catch {
    return false
  }
}

/** The processes `netstat -ano` says listen on loopback port `port`:
 * a TCP line from `127.0.0.1:<port>` to `0.0.0.0:0`, whatever word the
 * system's language has for its state, its pid last. */
export const listenersIn = (said: string, port: number) =>
  said.split(/\r?\n/).flatMap((line) => {
    const fields = line.trim().split(/\s+/)
    return fields[0] === "TCP" &&
      fields[1] === `127.0.0.1:${port}` &&
      fields[2] === "0.0.0.0:0"
      ? [Number(fields.at(-1))]
      : []
  })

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
