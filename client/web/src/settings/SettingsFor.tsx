/**
 * "Settings for: This Mac / arc" (ADR 0106, decision 7, step 5b; Roma's
 * pick A, 2026-11-12): under the crumb, in a section with a part of the
 * machine's, which machine's part it shows. This one and each other in
 * `hosts.toml`, by the name and icon the Window shows it by. While the
 * one picked is not live, its pill says so under the switch.
 */
import { Segment, Segments } from "@banda/ui/components/segments"
import { LaptopIcon, LayersIcon } from "lucide-react"
import { useId } from "react"
import type { Shown } from "@banda/core"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"

/** "This Mac", as a choice reads. */
const THIS = THIS_COMPUTER.charAt(0).toUpperCase() + THIS_COMPUTER.slice(1)

export function SettingsFor({
  of = "Settings",
  hosts,
  all,
  on,
  onPick,
}: {
  /** What it switches, as its label says it: "Usage for" (ADR 0120,
   * decision 5). */
  of?: string
  /** The other machines, as the Window shows them. */
  hosts: readonly Shown[]
  /** The one picked, by its key; none for this one. */
  on?: string
  /** Only a Sheet that can combine the readings has this choice. */
  all?: { picked: boolean; pick: () => void }
  onPick: (on: string | undefined) => void
}) {
  const choices = [
    { key: undefined, name: THIS, icon: <LaptopIcon /> },
    ...hosts.map((host) => ({
      key: host.name,
      name: host.named.name,
      icon: <MachineIcon icon={host.named.icon} />,
    })),
  ]
  const id = useId()
  return (
    <div className="flex flex-wrap items-center gap-2.5 border-b px-4 py-2 text-ui text-muted-foreground">
      <span
        id={id}
        className={all ? "sr-only @md/usage:not-sr-only" : undefined}
      >
        {of} for
      </span>
      <Segments aria-labelledby={id} className="max-w-full flex-wrap">
        {all && (
          <Segment checked={all.picked} onClick={all.pick}>
            <LayersIcon /> All machines
          </Segment>
        )}
        {choices.map((choice) => (
          <Segment
            key={choice.key ?? ""}
            checked={!all?.picked && choice.key === on}
            className="max-w-full"
            onClick={() => onPick(choice.key)}
          >
            {choice.icon}
            <span className="truncate">{choice.name}</span>
          </Segment>
        ))}
      </Segments>
    </div>
  )
}
