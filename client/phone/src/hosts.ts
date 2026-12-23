/**
 * The machines this phone reaches, as the client keeps its hosts
 * (`HostsDevice` of `client/core`, read by `KeptHosts`): the one it
 * paired at, and those that one says it was let in on besides
 * (`network.machines`; ADR 0124, decision 6; ADR 0152, decision 6). No
 * machine is the phone's own: the one it paired at is only the first
 * door, and each is reached by its host key through its relay, so the
 * rest answer while the first is off.
 */
import { type Address, type Engine, Unreachable } from "@banda/contract"
import type { Machine } from "@banda/contract/network"
import {
  type HostsDevice,
  type HostState,
  KeptHosts,
  keyNamed,
  type Names,
  sameData,
} from "@banda/core"

import type { Link, Native } from "./link"
import type { Paired } from "./pairing"
import { followMachines, type Listed } from "./tasks"

/** The key of the machine the phone paired at: it says its name itself,
 * on its own engine, as every machine does. */
export const FIRST = "first"

const KEPT = "machines.json"
/** A new phone can hear of another machine just before that machine
 * hears of this phone through the same network. Allow time for the
 * pairing to arrive after that machine's first refusal. */
const ARRIVING = 5_000

/** A machine the phone reaches: through its relay. */
type Relayed = Machine & { relay: string }

const text = (value: unknown): value is string =>
  typeof value === "string" && value !== ""

/** A host can admit the phone again as a different device. Give that
 * admission a fresh engine, list and drafts even if the Task IDs match.
 * A rename or a change of relay does not change the admission. */
export const admission = (machine: { host_key: string; device: string }) =>
  `${machine.host_key}.${machine.device}`

export function keyed(
  machines: readonly Machine[],
  paired: Paired
): Map<string, Relayed> {
  const by = new Map<string, Relayed>()
  const seen = new Set([paired.hostKey])
  for (const { host_key, relay, name, device } of machines) {
    if (!relay || !host_key || !device || seen.has(host_key)) continue
    seen.add(host_key)
    by.set(admission({ host_key, device }), { host_key, relay, name, device })
  }
  return by
}

/** The link reads each address, including the first invitation's. */
export const addressOf = (native: Native, key: string, relay: string) =>
  native.machine(key, relay)

/** The machines kept from before, those that read. */
function kept(native: Native, paired: Paired): Machine[] {
  try {
    const read: unknown = JSON.parse(native.read(KEPT) ?? "[]")
    if (
      !read ||
      typeof read !== "object" ||
      !("host" in read) ||
      read.host !== paired.hostKey ||
      !("device" in read) ||
      read.device !== paired.device ||
      !("machines" in read) ||
      !Array.isArray(read.machines)
    )
      return []
    return read.machines.flatMap((one: Partial<Machine> | null) =>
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

/** One session for each host. The machine paired at hands over the
 * rest, now and as they change. Older engines end that stream. */
export function followNetwork(
  port: PhoneHosts,
  told: (now: Listed) => void,
  each?: (engine: Engine) => () => void
) {
  const kept = new KeptHosts(port, port.names)
  // A dial can go silent before the welcome. wake alone leaves it
  // running, as does anew while the connection has not opened yet.
  const redial = (key: string) => {
    const engine = kept.engine(key)
    if (engine.status.state === "connecting")
      engine.away(new Unreachable(key, "Reconnecting to the machine."))
    if (engine.status.state === "open") engine.anew()
    else engine.wake()
  }
  // A silent link can still be open, or its dial silent. Told before
  // KeptHosts, which wakes a lost one: the dial it starts is no silent one.
  const unshown = port.shown?.(() => {
    for (const { name } of kept.get()) if (kept.engine(name).stale) redial(name)
  })
  const unfollow = kept.follow()
  // Only a machine newly handed to us may still be hearing of us.
  // Those already on disk had their chance on the earlier launch.
  const known = new Set(kept.get().map(({ name }) => name))
  // The first Task list can arrive before the machine names its peers.
  // Display it at once, but don't route a tap on that partial answer.
  let named = false
  let last: Listed | undefined
  const tell = (now: Listed) => {
    last = now
    told(named ? now : { ...now, complete: false })
  }
  const stop = followMachines(kept, tell, (name, engine) => {
    const detach = each?.(engine)
    if (name !== FIRST) {
      if (known.has(name)) return detach
      known.add(name)
      let answered = false
      let later: ReturnType<typeof setTimeout> | undefined
      const unwatch = engine.watch(({ state }) => {
        if (answered || (state !== "open" && state !== "refused")) return
        answered = true
        if (state === "refused")
          later = setTimeout(() => kept.confirm(name, engine), ARRIVING)
      })
      return () => {
        clearTimeout(later)
        unwatch()
        detach?.()
      }
    }
    named = false
    const ready = () => {
      if (named) return
      named = true
      if (last?.complete) told(last)
    }
    const end = engine.stream(
      undefined,
      "network.machines",
      {},
      (all) => {
        for (const key of port.hand(all)) redial(key)
        ready()
      },
      // Older engines don't offer the stream.
      (refusal) => {
        if (refusal) ready()
      }
    )
    return () => {
      end()
      detach?.()
    }
  })
  return () => {
    unshown?.()
    unfollow()
    stop()
  }
}

/** The phone's hosts, and what the frame does with them. */
export type PhoneHosts = HostsDevice & {
  names: Names
  /** Machine `name` as a page is shown at it: its address, its host key
   * and the device the phone is there, the same object while that
   * address and device stay. None for one the phone was not let in on,
   * or whose address does not read. */
  at: (name: string) => Paired | undefined
  /** Takes the machines the one paired at says now, in place of those
   * kept, and tells who follows. Returns the admissions whose relay
   * changed so that an existing connection can be renewed. */
  hand: (handed: readonly Machine[]) => string[]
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
  let now = keyed(kept(native, paired), paired)
  const following = new Set<(hosts: HostState[]) => void>()
  const states = () => [FIRST, ...now.keys()].map(hostOf)
  const places = new Map<string, Paired | undefined>()
  const at = (name: string): Paired | undefined => {
    if (name === FIRST) return paired
    if (!places.has(name)) {
      const machine = now.get(name)
      if (!machine) return
      let place: Paired | undefined
      try {
        // The link alone reads an address: a key that is no key, or a
        // relay that does not read, is no machine to dial.
        place = {
          device: machine.device,
          hostKey: machine.host_key,
          address: addressOf(native, machine.host_key, machine.relay),
        }
      } catch {
        place = undefined
      }
      places.set(name, place)
    }
    return places.get(name)
  }
  return {
    names: {
      seen: (key) => keyNamed(now.get(key)?.name ?? ""),
      follow: (engine, _key, take) =>
        engine.watch((status) => {
          if (status.state === "open" && status.named)
            take({ ...keyNamed(status.named.name), ...status.named })
        }),
    },
    alone: true,
    byAdmission: true,
    power: false,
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
              ? `${now.get(name)?.name} has no address to reach.`
              : "This phone was not let in there."
          )
        )
      return Promise.resolve({
        url: place.address,
        door: { device: place.device, hostKey: place.hostKey, sign: link.sign },
      })
    },
    hand: (handed) => {
      const next = keyed(handed, paired)
      if (sameData([...now], [...next])) return []
      const moved: string[] = []
      for (const [key, before] of now) {
        const after = next.get(key)
        if (before.relay === after?.relay) continue
        places.delete(key)
        if (after) moved.push(key)
      }
      now = next
      try {
        native.write(
          KEPT,
          JSON.stringify({
            host: paired.hostKey,
            device: paired.device,
            machines: [...next.values()],
          })
        )
      } catch {
        // A phone out of space still follows the machines it just heard.
      }
      for (const tell of following) tell(states())
      return moved
    },
  }
}
