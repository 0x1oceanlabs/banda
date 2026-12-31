/**
 * This machine kept awake by the Person's hand, as the Banda menu finds it
 * (ADR 0233, decision 3): a switch among the actions, by the key the cup
 * on the Bar turns, `awake-until` in machine.toml.
 */
import type { Engine } from "@banda/contract"
import { useHereNamed } from "@banda/core/react"
import { useMinute } from "@banda/ui/hooks/use-now"
import { wakes } from "@banda/ui/lib/words"
import type { MenuRow } from "@banda/ui/module"
import { CoffeeIcon } from "lucide-react"
import { useMemo } from "react"
import { device } from "../../boot"
import { useLookSettings } from "../../look"
import { AWAKE_UNTIL, type ByHand, byHandValue } from "../../machines/by-hand"
import { useByHand } from "../../settings/KeepAwakeRow"
import { FILE, writeMachine } from "../../settings/machine-settings"
import { openedEngine } from "../../settings/write"

/** This machine by its name, and until when the Person's hand keeps it awake
 * (`useByHand`): what the cup and the menu's switch show. */
export function useKeptHere() {
  const name = useHereNamed()?.name ?? "this machine"
  const now = useMinute()
  const setting = useLookSettings()[FILE]?.[AWAKE_UNTIL]
  return { name, now, ...useByHand(setting, now) }
}

/** The switch, for the actions' source to list. None on a device that is
 * not its machine's own window, which may not turn it, as with the theme,
 * nor on Windows, where nothing holds a machine yet (ADR 0090). */
export function useAwakeRow(): MenuRow | undefined {
  const { name, now, by, picked } = useKeptHere()
  const on = by !== "off"
  const until = typeof by === "number" ? `Until ${wakes(by, now)}` : undefined
  const can = device.settings.own() && !/Windows/.test(navigator.userAgent)
  const engine = can ? openedEngine() : undefined
  return useMemo(
    () => engine && awakeRow(engine, name, on, picked, until),
    [engine, name, on, picked, until]
  )
}

export const awakeRow = (
  engine: Engine,
  name: string,
  on: boolean,
  /** Hears what was written, till the look says it. */
  picked: (by: ByHand) => void,
  until?: string
): MenuRow => ({
  id: "awake",
  title: `Keep ${name} awake`,
  words: ["sleep caffeine"],
  icon: <CoffeeIcon />,
  aside: until,
  on,
  here: async () => {
    const to = on ? "off" : "turned-off"
    await writeMachine(engine, AWAKE_UNTIL, byHandValue(to))
    picked(to)
    return on
      ? `${name} sleeps by itself when idle`
      : `${name} stays awake until you turn it off`
  },
})
