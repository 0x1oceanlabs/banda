import { type Action, defineModule } from "@banda/ui/module"
import { paneOf } from "@banda/ui/pane"
import { GaugeIcon } from "lucide-react"
import { accounts, connect, signIn, signInElsewhere } from "./accounts/fill"
import { setUp, setUpSheet } from "./accounts/setup/SettingUp"
import { startWordAhead } from "./ahead"
import { LimitsWidget } from "./LimitsWidget"
import { pickLook, SETTINGS } from "./look"
import { usagePane } from "./UsagePane"

export { usagePane }
export type { UsageArgs } from "./UsagePane"

/** Opens the Usage Pane from the Banda menu (ADR 0043, decision 6), the
 * one shown if there is. */
const openUsage: Action = {
  id: "harnesses.usage",
  title: "Usage",
  section: "Agents",
  run: (window) =>
    window.open(paneOf(usagePane, usagePane.start!), undefined, {
      again: false,
    }),
}

export const harnesses = defineModule({
  id: "harnesses",
  engine: true,
  panes: [usagePane],
  actions: [openUsage, pickLook, setUp],
  top: [setUpSheet],
  slots: [accounts, signIn, signInElsewhere, connect],
  start: startWordAhead,
  bar: [
    {
      id: "harnesses.limits",
      name: "Limits",
      icon: GaugeIcon,
      when: "shows once an Agent says its limits",
      about:
        "The room left of each Agent's best account; click for each account's limits.",
      settings: SETTINGS,
      Widget: LimitsWidget,
    },
  ],
})
