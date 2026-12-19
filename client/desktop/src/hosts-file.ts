/**
 * The text of `hosts.toml`, and its one writer: what it lists, read and
 * checked, and each change Banda makes to it, made on its text so every
 * comment and other entry stays as it was (ADR 0081, decision 13; ADR
 * 0152, decision 2). Plain functions, no Effect: the hosts Banda reaches
 * (hosts.ts) read and change the file through them.
 */
import { readFileSync, statSync } from "node:fs"
import { writeWholeIf } from "@banda/desktop-kit"
import { parse } from "smol-toml"
import { type Listed, isDoor, RELAY } from "./routes"
import { KEPT, machineOf, NAME } from "./joined"

/** A host's name: plain, and none of the names Banda keeps for its own. */
/** Where ssh goes: a Host of the ssh config, `user@machine` or an
 * `ssh://` link, in characters no shell takes for its own, should a
 * `ProxyCommand` hand it one; not an option. */
export const DESTINATION = /^(?!-)[A-Za-z0-9._@:[\]/-]+$/
/** The `banda` there: a whole path, or one from home, in characters the
 * remote shell takes as they are. */
const BANDA = /^(?:\/|~\/)[A-Za-z0-9._/~-]+$/

/** `hosts.toml`'s `text` as TOML, or why it is not. */
export function tableOf(text: string): Record<string, unknown> | string {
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
export function hostsIn(table: Record<string, unknown>): {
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
export function refusalOf(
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
export function addressRefusal(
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
export function textOf(file: string): { text: string } | { why: string } {
  try {
    return { text: readFileSync(file, "utf8") }
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return { text: "" }
    return { why: `it cannot be read: ${String(error)}` }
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
export const tablesIn = (table: Record<string, unknown> | string) =>
  (typeof table === "string" ? [] : listOf(table)).filter(
    (one): one is { name?: unknown; ssh?: unknown; door?: unknown } =>
      typeof one === "object" && one !== null && !Array.isArray(one)
  )

/** Why a host at `ssh`, or at `door`, cannot go beside the hosts
 * `others`: one of them reaches its machine already, at this address or
 * another (`machineOf`), as `roma@arc` and `arc` do, or at this door. */
export function reachedBy(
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

/** Banda's words for a host `name` it does not have. */
export const noHostWords = (name: string) =>
  `There is no host ${JSON.stringify(name)} in hosts.toml.`

/** The mode of `file`, to keep as it is written anew; none when it is not
 * there. */
function modeOf(file: string): number | undefined {
  try {
    return statSync(file).mode & 0o777
  } catch {
    return undefined
  }
}
