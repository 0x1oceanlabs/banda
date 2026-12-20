/**
 * The machines this phone reaches, as the client keeps its hosts
 * (`HostsDevice` of `client/core`, read by `KeptHosts`): the one it
 * paired at, and those that one says it was let in on besides
 * (`network.machines`; ADR 0124, decision 6; ADR 0152, decision 6). No
 * machine is the phone's own: the one it paired at is only the first
 * door, and each is reached by its host key through its relay, so the
 * rest answer while the first is off.
 */
import type { Address } from "@banda/contract"
import type { Machine } from "@banda/contract/network"
import {
  type HostsDevice,
  type HostState,
  keyNamed,
  type Names,
  sameData,
} from "@banda/core"

import type { Link, Native } from "./link"
import type { Paired } from "./pairing"

/** The key of the machine the phone paired at: it says its name itself,
 * on its own engine, as every machine does. */
export const FIRST = "first"

const KEPT = "machines.json"

/** A machine the phone reaches: through its relay. */
type Relayed = Machine & { relay: string }

const text = (value: unknown): value is string =>
  typeof value === "string" && value !== ""

/**
 * The machines by the key the list has each under: its name, and a number
 * after it for a second of that name. One with no relay is none of the
 * phone's, as one with no door is none of a browser's (ADR 0177,
 * decision 4); nor is the machine paired at, which has its own key, or
 * one handed twice, by its host key.
 */
export function keyed(
  machines: readonly Machine[],
  paired: Paired
): Map<string, Relayed> {
  const by = new Map<string, Relayed>()
  const seen = new Set([paired.hostKey])
  for (const machine of machines) {
    const { relay } = machine
    if (relay === undefined || seen.has(machine.host_key)) continue
    seen.add(machine.host_key)
    let key = machine.name
    for (let n = 2; key === FIRST || by.has(key); n++)
      key = `${machine.name} ${n}`
    by.set(key, { ...machine, relay })
  }
  return by
}

/** The machines kept from before, those that read. */
function kept(native: Native): Machine[] {
  try {
    const read: unknown = JSON.parse(native.read(KEPT) ?? "[]")
    if (!Array.isArray(read)) return []
    return read.flatMap((one: Partial<Machine> | null) =>
      one && text(one.name) && text(one.host_key) && text(one.device)
        ? [
            {
              name: one.name,
              host_key: one.host_key,
              device: one.device,
              ...(text(one.relay) && { relay: one.relay }),
            },
          ]
        : []
    )
  } catch {
    return []
  }
}

/** A machine as the hosts tell it: reached, until its own connection
 * says otherwise (`alone`). */
const hostOf = (name: string): HostState => ({
  name,
  state: "live",
  build: null,
  version: null,
  own: { build: null, version: null },
})

/** The machines' names as they say them themselves: each in its own
 * engine's welcome, and none kept, so the one paired at has no name
 * until it first answers. */
export const names: Names = {
  seen: (key) =>
    key === FIRST ? { ...keyNamed(key), name: "" } : keyNamed(key),
  follow: (engine, _key, take) =>
    engine.watch((status) => {
      if (status.state === "open" && status.named)
        take({ ...keyNamed(status.named.name), ...status.named })
    }),
}

/** The phone's hosts, and what the frame does with them. */
export type PhoneHosts = HostsDevice & {
  /** Machine `name` as a page is shown at it: its address, its host key
   * and the device the phone is there, the same object until the
   * machines are handed anew. None for one the phone was not let in on,
   * or whose address does not read. */
  at: (name: string) => Paired | undefined
  /** Takes the machines the one paired at says now, in place of those
   * kept, and tells who follows. */
  hand: (handed: readonly Machine[]) => void
  /** Forgets them with the pairing: nothing handed is kept after it. */
  forget: () => void
}

/**
 * The hosts of a phone paired as `paired`. `shown` calls back each time
 * the app is in front again, and returns how to stop: the frame gives it
 * the system's word.
 */
export function hosts(
  native: Native,
  link: Link,
  paired: Paired,
  shown: (take: () => void) => () => void
): PhoneHosts {
  let now = keyed(kept(native), paired)
  let forgotten = false
  const following = new Set<(hosts: HostState[]) => void>()
  const states = () => [FIRST, ...now.keys()].map(hostOf)
  let places = new Map<string, Paired | undefined>()
  const at = (name: string): Paired | undefined => {
    if (name === FIRST) return paired
    if (!places.has(name)) {
      const machine = now.get(name)
      let place: Paired | undefined
      try {
        // The link alone reads an address: a key that is no key, or a
        // relay that does not read, is no machine to dial.
        place = machine && {
          device: machine.device,
          hostKey: machine.host_key,
          address: native.machine(machine.host_key, machine.relay),
        }
      } catch {
        place = undefined
      }
      places.set(name, place)
    }
    return places.get(name)
  }
  return {
    alone: true,
    shown,
    follow: (take) => {
      following.add(take)
      take(states())
      return () => void following.delete(take)
    },
    at,
    engine: (name): Promise<Address> => {
      const place = at(name)
      if (!place)
        return Promise.reject(
          new Error(
            now.has(name)
              ? `${name} has no address to reach.`
              : "This phone was not let in there."
          )
        )
      return Promise.resolve({
        url: place.address,
        door: { device: place.device, hostKey: place.hostKey, sign: link.sign },
      })
    },
    hand: (handed) => {
      if (forgotten) return
      const next = keyed(handed, paired)
      if (sameData([...now], [...next])) return
      now = next
      places = new Map()
      native.write(KEPT, JSON.stringify([...next.values()]))
      for (const tell of following) tell(states())
    },
    forget: () => {
      forgotten = true
      now = new Map()
      places = new Map()
      native.write(KEPT, "")
    },
  }
}
