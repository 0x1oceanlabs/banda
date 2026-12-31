/**
 * The other machines as the Banda menu finds them, by name (ADR 0095,
 * decision 8): choosing one opens its row in Settings → Machines.
 */
import { type Shown, useHosts } from "@banda/core/react"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import type { FindProps, MenuRow, Source } from "@banda/ui/module"
import { useLayoutEffect, useMemo } from "react"

/** The machines whose names hold `words`; none before a word is typed. */
export function machineRows(
  hosts: readonly Shown[],
  words: string
): readonly MenuRow[] {
  const typed = words.toLowerCase()
  if (!typed) return NONE
  const rows = hosts
    .filter(({ named }) => named.name.toLowerCase().includes(typed))
    .map(({ name, named }): MenuRow => ({
      id: `machines.${name}`,
      title: named.name,
      detail: "Machine settings",
      icon: (
        <MachineIcon
          icon={named.icon}
          size={14}
          className="text-muted-foreground"
        />
      ),
      run: (window) =>
        window.run("settings.open", { link: `machines/${name}` }),
    }))
  // The same none for each letter, so the menu is not drawn again for it.
  return rows.length > 0 ? rows : NONE
}

const NONE: readonly MenuRow[] = []

export const machinesSource: Source = {
  id: "machines",
  label: "Machines",
  Find: function FindMachines({ words, at, found }: FindProps) {
    const hosts = useHosts()
    const typed = at.entered ? "" : words
    const rows = useMemo(() => machineRows(hosts, typed), [hosts, typed])
    useLayoutEffect(() => found(rows), [found, rows])
    return null
  },
}
