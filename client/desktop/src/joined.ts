/**
 * Which hosts main reaches, and by what names: the hosts of `hosts.toml`,
 * then each machine this device was handed (`network.machines`; ADR
 * 0152, decision 6; ADR 0164, decision 8) that is none of them, each
 * machine once, by a name no other host has. A row of the file that is
 * a machine handed keeps its ssh settings, and is reached by what it was
 * handed where it keeps no pairing of its own.
 */
import { doorWords } from "@banda/core"
import type { Machine } from "@banda/contract/network"
import {
  DEVICE,
  type Door,
  doorKept,
  doorsKept,
  HOST_KEY,
  type Listed,
  isDoor,
  provedKept,
  RELAY,
  type Run,
  whereOf,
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

/** A name for a machine handed as `name`, at `door` or at its relay alone,
 * past the names `taken`: its door's, or where it has none its own. */
const nameOf = (
  name: string,
  door: string | undefined,
  taken: readonly { name?: unknown }[]
) => nameFrom(door === undefined ? name : doorWords(door), taken)

/** The machines handed, as hosts: only what Banda takes of another
 * machine's word, and one machine once, by its host key, as a browser
 * takes it; by the name its machine says, where it is one a host takes.
 * One is at its door, or, as one of the file's joined through its relay,
 * at that relay alone. */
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
      name: NAME.test(name) && !KEPT.has(name) ? name : nameOf(name, door, []),
      ...(door === undefined ? { relay } : { door }),
      handed: { hostKey: host_key, device, build: null, version: null, door },
    })
  }
  return now
}

/** The host of `file` that is the machine at `door`, or the one that
 * proved `hostKey`, by its name; none where none is. One machine is one
 * host: a key another host proved is that machine, by another address. */
export function addedAs(
  file: readonly Listed[],
  door: string,
  hostKey: string,
  run: Run,
  proved = provedKept(run)
): string | undefined {
  const holder = proved[hostKey]
  const kept = doorsKept(run)
  return file.find(
    (one) =>
      one.door === door ||
      (holder !== undefined && whereOf(one) === holder) ||
      (one.relay !== undefined && kept[one.name]?.hostKey === hostKey)
  )?.name
}

/** The hosts to reach: `file`'s, then each of `handed` that is none of
 * them, by a name none of them has; and what each host that is a machine
 * handed was handed by, by its name, one of the file's too. */
export function joinedOf(
  file: readonly Listed[],
  handed: readonly Listed[],
  run: Run
): { hosts: Listed[]; handedAs: Map<string, Door> } {
  const handedAs = new Map<string, Door>()
  if (handed.length === 0) return { hosts: [...file], handedAs }
  const proved = provedKept(run)
  const taken: { name?: unknown }[] = [...file]
  const more = handed.flatMap((one) => {
    const { name, door, handed: at } = one
    const row = addedAs(file, door ?? "", at?.hostKey ?? "", run, proved)
    if (row !== undefined) {
      if (at) handedAs.set(row, at)
      return []
    }
    const free = !taken.some((other) => other.name === name)
    const as = free ? name : nameOf(name, door, taken)
    taken.push({ name: as })
    if (at) handedAs.set(as, at)
    return [{ ...one, name: as }]
  })
  const rows = file.map((row) => {
    const at = handedAs.get(row.name)
    return at && !doorKept(row, run) ? { ...row, handed: at } : row
  })
  return { hosts: [...rows, ...more], handedAs }
}
