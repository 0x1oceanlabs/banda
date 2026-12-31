/**
 * The other machines as the Banda menu finds them, by name (ADR 0095,
 * decision 8): choosing one opens its row in Settings → Machines.
 */
import { type Shown, useHosts } from "@banda/core/react"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import type { FindProps, MenuRow, Source } from "@banda/ui/module"
import { useLayoutEffect, useMemo } from "react"
import { stateWords } from "./words"

/** Each machine, found by its name; one out of reach says so. */
export const machineRows = (hosts: readonly Shown[]): MenuRow[] =>
  hosts.map(({ name, named, state }) => ({
    id: `machines.${name}`,
    title: named.name,
    detail: "Machine settings",
    aside: state.state === "live" ? undefined : stateWords(state),
    icon: <MachineIcon icon={named.icon} size={20} />,
    run: (window) => window.run("settings.open", { link: `machines/${name}` }),
  }))

const NONE: readonly MenuRow[] = []

export const machinesSource: Source = {
  id: "machines",
  label: "Machines",
  kind: "Machine",
  sift: 5,
  Find: function FindMachines({ at, found }: FindProps) {
    const hosts = useHosts()
    const rows = useMemo(
      () => (at.entered ? NONE : machineRows(hosts)),
      [hosts, at.entered]
    )
    useLayoutEffect(() => found(rows), [found, rows])
    return null
  },
}
