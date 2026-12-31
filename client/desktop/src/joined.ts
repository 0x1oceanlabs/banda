/**
 * Which hosts main reaches, and by what names: the hosts of `hosts.toml`,
 * then each machine this device was handed (`network.machines`; ADR
 * 0152, decision 6; ADR 0164, decision 8) that is none of them, each
 * machine once, by a name no other host has. A row of the file that is
 * a machine handed keeps its ssh settings, and is reached by what it was
 * handed: this machine's engine keeps every pairing (#3045, 4c-2b).
 */
import { readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import type { Machine } from "@banda/contract/network"
import { sameData } from "@banda/core"
import { writeWhole } from "@banda/desktop-kit"
import { Schema } from "effect"
import { isKeptBy, provedKept, provedLast, whereOf } from "./proved"
import {
  DEVICE,
  type Door,
  HOST_KEY,
  type Listed,
  isDoor,
  RELAY,
  type Run,
} from "./routes"

/** The letters a host's name takes. */
export const NAME = /^[a-z0-9-]+$/
/** The names Banda keeps for its own. */
export const KEPT = new Set(["local", "this"])

/** The machine an ssh destination names, as its config's Host or
 * HostName would: no `ssh://`, user, port or brackets, in lowercase. A
 * bare address with two `:` or more is an IPv6 one, whole. */
export const machineOf = (ssh: string) => {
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

/** The machines handed, as hosts: only what Banda takes of another
 * machine's word, and one machine once, by its host key, as a browser
 * takes it; by the name its machine says, made one a host takes, whatever
 * road it has. One is at its door, or, as one of the file's joined
 * through its relay, at that relay alone. */
export function handedFrom(machines: readonly Machine[]): Listed[] {
  const now: Listed[] = []
  for (const { name, host_key, device, ...said } of machines) {
    const door = said.door && isDoor(said.door) ? said.door : undefined
    const relay = said.relay && RELAY.test(said.relay) ? said.relay : undefined
    if (
      (door === undefined && relay === undefined) ||
      !HOST_KEY.test(host_key) ||
      !DEVICE.test(device) ||
      now.some((one) => one.handed?.hostKey === host_key)
    )
      continue
    now.push({
      name: NAME.test(name) && !KEPT.has(name) ? name : nameFrom(name, []),
      ...(door === undefined ? { relay } : { door }),
      handed: { hostKey: host_key, device, door, relay },
    })
  }
  return now
}

/** The host of `file` that is the machine at `door`, or the one that
 * proved `hostKey`; none where none is. One machine is one
 * host: a key another host proved is that machine, by another address,
 * and one joined through its relay proved it by its name. */
export function addedAs(
  file: readonly Listed[],
  door: string,
  hostKey: string,
  proved: Record<string, string>,
  last = provedLast(proved)
): Listed | undefined {
  const by = proved[hostKey]
  // What a row goes by first: its name can be another's ssh address.
  return (
    file.find((one) => one.door === door || (by && whereOf(one) === by)) ??
    file.find((one) => by && isKeptBy(one, by, last))
  )
}

const Given = Schema.Struct({ said: Schema.String, as: Schema.String })
const NamedKept = Schema.fromJsonString(Schema.Record(Schema.String, Given))

/** The name each machine handed was given, by its host key, with the name
 * it said then: it keeps it while it says the same, as another host
 * comes or goes, and as main or the engine starts again. */
export type Named = Map<string, typeof Given.Type>

/** The file of those names, beside that of the host keys (`proved`). */
const namesBy = (proved: string) => join(dirname(proved), "host-names.json")

/** The names kept beside `proved`, as main starts: none with no file, or
 * where it does not read. */
export function namedBy(proved: string | undefined): Named {
  if (proved === undefined) return new Map()
  try {
    const kept = Schema.decodeUnknownSync(NamedKept)(
      readFileSync(namesBy(proved), "utf8")
    )
    return new Map(Object.entries(kept))
  } catch {
    return new Map()
  }
}

/** Keeps the run's names in that file, where it says others. Not written,
 * that is said, and they hold for this run. */
function keepNamed({ proved, namedHere }: Run): void {
  if (proved === undefined) return
  const now = Object.fromEntries(namedHere)
  if (sameData(now, Object.fromEntries(namedBy(proved)))) return
  const file = namesBy(proved)
  try {
    writeWhole(file, `${JSON.stringify(now, null, 2)}\n`, 0o600)
  } catch (error) {
    console.error(`banda: ${file} cannot be written: ${String(error)}`)
  }
}

/** The hosts to reach: `file`'s, then each of `handed` that is none of
 * them, by a name none of them has, which it keeps (`Named`);
 * and what each host that is a machine handed was handed by, by its
 * name, one of the file's too, which is reached by it. */
export function joinedOf(
  file: readonly Listed[],
  handed: readonly Listed[],
  run: Run
): { hosts: Listed[]; handedAs: Map<string, Door> } {
  const handedAs = new Map<string, Door>()
  // Another row may come by the name of one that went.
  for (const name of run.rowsHere.keys())
    if (!file.some((row) => row.name === name)) run.rowsHere.delete(name)
  // None handed is an engine that starts again too: it lets go of no name.
  if (handed.length === 0) return { hosts: [...file], handedAs }
  const named = run.namedHere
  const proved = provedKept(run)
  const last = provedLast(proved)
  const rowOf = ({ door, handed: at }: Listed) =>
    addedAs(file, door ?? "", at?.hostKey ?? "", proved, last)
  const taken: { name?: unknown }[] = [...file]
  const free = (name: string) => !taken.some((other) => other.name === name)
  const by = new Map(handed.map((one) => [one.handed?.hostKey, one]))
  // Those that keep their name first, whatever their place in the list: a
  // new machine is named past them.
  for (const [key, { said, as }] of named) {
    const one = by.get(key)
    const row = one && rowOf(one)
    if (one?.name !== said || !(row ? row.name === as : free(as)))
      named.delete(key)
    else if (!row) taken.push({ name: as })
  }
  const more = handed.flatMap((one) => {
    const { name, handed: at } = one
    const row = rowOf(one)
    if (row) {
      // Of two that proved its ssh address, the one that did so last is
      // there. A door proves none anew: the last handed is.
      const its = handedAs.get(row.name)?.hostKey
      if (at && !(row.ssh && its && last[row.ssh] === its))
        handedAs.set(row.name, at)
      return []
    }
    let as = at && named.get(at.hostKey)?.as
    if (as === undefined) {
      as = free(name) ? name : nameFrom(name, taken)
      taken.push({ name: as })
      if (at) named.set(at.hostKey, { said: name, as })
    }
    if (at) handedAs.set(as, at)
    return [{ ...one, name: as }]
  })
  keepNamed(run)
  const rows = file.map((row) => {
    const at = handedAs.get(row.name)
    if (!at) return row
    run.rowsHere.set(row.name, at.hostKey)
    return { ...row, handed: at }
  })
  return { hosts: [...rows, ...more], handedAs }
}

/** Whether `one` is reached as this machine's engine holds it and by no
 * ssh: that hold moves to a road the machine says anew by itself. */
const heldAlone = (one: Listed) =>
  one.handed !== undefined && one.ssh === undefined

/** What changes from hosts `before` to hosts `after`, by name: the hosts
 * that come, those that go, and those whose `ssh`, `door` or `banda`
 * changed, which are reached again. The id this device has there is no
 * change: the engine's hold goes by a new one itself (#3358, #5208). */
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
            old.banda !== one.banda ||
            old.handed?.hostKey !== one.handed?.hostKey ||
            (!heldAlone(one) &&
              (old.door !== one.door || old.relay !== one.relay)))
        )
      })
    ),
  }
}
