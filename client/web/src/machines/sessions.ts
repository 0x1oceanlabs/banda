import { sameData, type Shown } from "@banda/core"
import { HostsContext, useHostsBy } from "@banda/core/react"
import type { WidgetMachine } from "@banda/ui/module"
import { useContext, useMemo } from "react"

/** One set of other machines for Sheets and the bar (ADR 0213).
 * The directory gives a machine ID only to the first host for that
 * machine, and keeps it while away. A change to a Project or a battery
 * reading leaves the same sessions in place. */
const sessionsOf = (hosts: readonly Shown[]): Omit<WidgetMachine, "engine">[] =>
  hosts.flatMap(({ name, named, machine, state, asOf }) =>
    machine === undefined
      ? []
      : [{ name, named, away: state.state !== "live", asOf }]
  )

export function useShownSessions() {
  const hosts = useContext(HostsContext)
  const shown = useHostsBy(sessionsOf, sameData)
  return useMemo(
    () => shown.map((one) => ({ ...one, engine: hosts.engine(one.name) })),
    [shown, hosts]
  )
}
