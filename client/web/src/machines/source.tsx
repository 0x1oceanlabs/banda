/**
 * The machines as the Banda menu finds them, by name, this one first (ADR
 * 0095, decision 8): choosing one looks into it (ADR 0233, decision 4).
 */
import type { Named } from "@banda/contract/machines"
import { type Shown, useHereNamed, useHosts } from "@banda/core/react"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import type { FindProps, MenuRow, Source } from "@banda/ui/module"
import { useLayoutEffect, useMemo } from "react"
import { machineIn } from "./look-in"
import { stateWords, THIS_MACHINE } from "./words"

/** Each machine, found by its name; one out of reach says so. `here` is this
 * one, once its engine said its name. */
export const machineRows = (
  hosts: readonly Shown[],
  here?: Named
): MenuRow[] => [
  ...(here ? [{ ...rowOf(here), detail: THIS_MACHINE.name }] : []),
  ...hosts.map(({ name, named, state }) => ({
    ...rowOf(named, name),
    aside: state.state === "live" ? undefined : stateWords(state),
  })),
]

const rowOf = (named: Named, host?: string) => ({
  id: `machines.${host ?? ""}`,
  title: named.name,
  icon: <MachineIcon icon={named.icon} size={20} />,
  inside: machineIn(named, host),
})

const NONE: readonly MenuRow[] = []

export const machinesSource: Source = {
  id: "machines",
  label: "Machines",
  kind: "Machine",
  sift: 5,
  Find: function FindMachines({ at, found }: FindProps) {
    const hosts = useHosts()
    const here = useHereNamed()
    const rows = useMemo(
      () => (at.entered ? NONE : machineRows(hosts, here)),
      [hosts, here, at.entered]
    )
    useLayoutEffect(() => found(rows), [found, rows])
    return null
  },
}
