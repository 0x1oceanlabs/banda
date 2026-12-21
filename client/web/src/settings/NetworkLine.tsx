import { useCallback } from "react"
import { sameData, Store, useSelected } from "@banda/core/react"
import type { Engine } from "@banda/contract"
import type { Unmet } from "@banda/contract/network"
import { RowFrame } from "@banda/ui/components/setting-row"
import { unmetWords } from "./machines"

/** Each piece names every machine not met. Follow it once from the first
 * open row to the last, even if Settings is drawn in two places. */
type Hearing = {
  list: Store<ReadonlyMap<string, Unmet>>
  readers: number
  stop: () => void
}

const heard = new WeakMap<Engine, Hearing>()

function follow(home: Engine, read: () => void) {
  let hearing = heard.get(home)
  if (!hearing) {
    const list = new Store<ReadonlyMap<string, Unmet>>(new Map())
    const stop = home.stream(
      undefined,
      "network.unmet",
      {},
      (all) => list.set(new Map(all.map((one) => [one.host_key, one]))),
      () => list.set(new Map())
    )
    hearing = { list, readers: 0, stop }
    heard.set(home, hearing)
  }
  hearing.readers++
  const leave = hearing.list.subscribe(read)
  return () => {
    leave()
    if (--hearing.readers === 0) {
      heard.delete(home)
      hearing.stop()
    }
  }
}

/** The "Network" line of another machine's row (#2831): only while
 * this machine did not meet it, so the two do not share the network, in
 * amber, with why and what to do, as this machine's engine says it. */
export function NetworkLine({
  home,
  hostKey,
  name,
  dataKey,
}: {
  /** This machine's engine, which meets the others. */
  home: Engine
  hostKey: string | undefined
  name: string
  dataKey: string
}) {
  const subscribe = useCallback(
    (read: () => void) => follow(home, read),
    [home]
  )
  const one = useSelected(
    subscribe,
    () =>
      hostKey === undefined
        ? undefined
        : heard.get(home)?.list.get().get(hostKey),
    sameData
  )
  if (!one) return null
  return (
    <RowFrame dataKey={dataKey} title="Network" wide>
      <p className="text-meta text-warning">{unmetWords(name, one)}</p>
    </RowFrame>
  )
}
