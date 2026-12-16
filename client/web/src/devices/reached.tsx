/**
 * The machines a window reaches, as its devices' parts name them, and a
 * device's kind as a picture.
 */
import { useContext, useMemo } from "react"
import type { Engine } from "@banda/contract"
import type { DeviceKind } from "@banda/contract/network"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import type { KeptHosts } from "@banda/core"
import {
  HostsContext,
  sameEach,
  type Shown,
  useHereNamed,
  useHostsBy,
} from "@banda/core/react"
import {
  GlobeIcon,
  type LucideIcon,
  MonitorIcon,
  SmartphoneIcon,
  TerminalIcon,
} from "lucide-react"
import type { Reached } from "./asking"

export const KIND_ICONS: Record<DeviceKind, LucideIcon> = {
  desktop: MonitorIcon,
  browser: GlobeIcon,
  phone: SmartphoneIcon,
  cli: TerminalIcon,
}

/** The machines the window reaches now, this one first. Made again
 * only as one comes or goes, or is named anew, so each door is heard
 * once. */
export function useReached(engine: Engine): readonly Reached[] {
  const hosts = useContext(HostsContext)
  const here = useHereNamed()?.name ?? THIS_COMPUTER
  const live = useHostsBy(liveNamed, sameEach)
  return useMemo(
    () => reachedOf(hosts, engine, here, live),
    [engine, hosts, here, live]
  )
}

/** Every machine `hosts` has now, away ones too, this one first by
 * `engine`: as `useReached`, read once, as when what a window does
 * outlives its screen. One away fails at once, which names it. */
export function reachedNow(hosts: KeptHosts, engine: Engine): Reached[] {
  const here = hosts.hereNamed.get()?.name ?? THIS_COMPUTER
  return reachedOf(hosts, engine, here, hosts.get().map(namedOf))
}

/** The machine of the host key `hostKey` among those `hosts` has, by the
 * name the window shows it by: its live entry, where it is listed twice. */
export function reachedBy(
  hosts: KeptHosts,
  hostKey: string
): Reached | undefined {
  const its = hosts.get().filter((one) => one.state.hostKey === hostKey)
  const host = its.find((one) => one.state.state === "live") ?? its[0]
  return (
    host && {
      engine: hosts.engine(host.name),
      name: host.named?.name ?? host.name,
    }
  )
}

/** This machine, by `engine` and its name `here`, then each host of
 * `named` (`namedOf`). */
const reachedOf = (
  hosts: KeptHosts,
  engine: Engine,
  here: string,
  named: readonly string[]
): Reached[] => [
  { engine, name: here },
  ...named.map((one) => {
    const [key, name] = one.split("\n") as [string, string]
    return { engine: hosts.engine(key), name, host: key }
  }),
]

/** A host's key and the name the window shows it by, as one word a
 * store compares. */
const namedOf = (one: Shown) => `${one.name}\n${one.named?.name ?? one.name}`

/** Each live host, as `namedOf` says it. */
const liveNamed = (hosts: readonly Shown[]): string[] =>
  hosts.filter((one) => one.state.state === "live").map(namedOf)
