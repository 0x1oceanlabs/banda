/**
 * This machine kept awake by the Person's hand, as the Banda menu finds it
 * (ADR 0233, decision 3): a switch among the actions, by the key the cup
 * on the Bar turns, `awake-until` in machine.toml.
 */
import { tomlOf } from "@banda/contract/settings"
import { useHereNamed } from "@banda/core/react"
import { useMinute } from "@banda/ui/hooks/use-now"
import { wakes } from "@banda/ui/lib/words"
import type { MenuRow } from "@banda/ui/module"
import { CoffeeIcon } from "lucide-react"
import { useMemo } from "react"
import { device } from "../../boot"
import { useLookSettings } from "../../look"
import { AWAKE_UNTIL, byHandOf } from "../../machines/by-hand"
import { FILE } from "../../settings/machine-settings"
import { onThisDevice, written } from "../../settings/write"

/** The switch, for the actions' source to list. None on a device that is
 * not its machine's own window, which may not turn it, as with the theme,
 * nor on Windows, where nothing holds a machine yet (ADR 0090). */
export function useAwakeRow(): MenuRow | undefined {
  const name = useHereNamed()?.name ?? "this machine"
  const now = useMinute()
  const by = byHandOf(useLookSettings()[FILE]?.[AWAKE_UNTIL]?.value, now)
  const on = by !== "off"
  const until = typeof by === "number" ? `Until ${wakes(by, now)}` : undefined
  const can = device.settings.own() && !/Windows/.test(navigator.userAgent)
  return useMemo(
    () => (can ? awakeRow(name, on, until) : undefined),
    [can, name, on, until]
  )
}

export const awakeRow = (
  name: string,
  on: boolean,
  until?: string
): MenuRow => ({
  id: "awake",
  title: `Keep ${name} awake`,
  words: ["sleep caffeine"],
  icon: <CoffeeIcon />,
  aside: until,
  on,
  here: async () => {
    await written(
      on
        ? onThisDevice.reset(FILE, AWAKE_UNTIL)
        : onThisDevice.set(FILE, AWAKE_UNTIL, tomlOf("turned-off"))
    )
    return on
      ? `${name} sleeps by itself when idle`
      : `${name} stays awake until you turn it off`
  },
})
