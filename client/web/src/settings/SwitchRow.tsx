/** A machine's settings as switches, and how one stands where the
 * Person may not change it (ADR 0179): the rows Settings → Machines
 * draws. */
import { Keyed } from "@banda/ui/components/setting-row"
import { Switch } from "@banda/ui/components/switch"
import { cn } from "@banda/ui/lib/utils"
import { withRefused } from "./machine-settings"

/** A setting of a machine.toml as a switch, with what it does; still while
 * `busy`, as while a write runs. */
export function SwitchRow({
  dataKey,
  title,
  about,
  on,
  busy,
  refused,
  onChange,
  className,
}: {
  dataKey: string
  title: string
  about: string
  on: boolean
  busy: boolean
  /** Why the Person may not change it, as the engine says: said in place
   * of `about`, and no switch. */
  refused?: string
  onChange: (on: boolean) => void
  className?: string
}) {
  return (
    <Keyed
      dataKey={dataKey}
      className={cn("flex items-center gap-3", className)}
    >
      <div className="min-w-0 flex-1">
        <div className="text-ui font-medium">{title}</div>
        <div className="text-meta text-muted-foreground">
          {withRefused(about, refused)}
        </div>
      </div>
      {refused ? (
        <Stands on={on} />
      ) : (
        <BusySwitch label={title} on={on} busy={busy} onChange={onChange} />
      )}
    </Keyed>
  )
}

/** How a setting the Person may not change stands, in words, where its
 * switch would be. */
export function Stands({ on }: { on: boolean }) {
  return (
    <span className="shrink-0 text-meta text-muted-foreground">
      {on ? "On" : "Off"}
    </span>
  )
}

/** A switch that, while `busy`, is greyed, said to be so, and takes no
 * click, yet keeps the focus, as a disabled one would not: the Person
 * turning it by the keys stays on it. */
export function BusySwitch({
  label,
  on,
  busy,
  onChange,
}: {
  label: string
  on: boolean
  busy: boolean
  onChange: (on: boolean) => void
}) {
  return (
    <span
      aria-disabled={busy || undefined}
      className={cn("flex", busy && "opacity-50")}
    >
      <Switch
        label={label}
        on={on}
        onChange={(next) => {
          if (!busy) onChange(next)
        }}
      />
    </span>
  )
}
