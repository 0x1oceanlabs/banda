import { useEffect, useState } from "react"
import type { Engine } from "@banda/contract"
import type { Unmet } from "@banda/contract/network"
import { RowFrame } from "@banda/ui/components/setting-row"
import { unmetWords } from "./machines"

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
  const [unmet, setUnmet] = useState<readonly Unmet[]>([])
  useEffect(
    () =>
      home.stream(undefined, "network.unmet", {}, setUnmet, () => setUnmet([])),
    [home]
  )
  const one = unmet.find((each) => each.host_key === hostKey)
  if (!one) return null
  return (
    <RowFrame dataKey={dataKey} title="Network" wide>
      <p className="text-meta text-warning">{unmetWords(name, one)}</p>
    </RowFrame>
  )
}
