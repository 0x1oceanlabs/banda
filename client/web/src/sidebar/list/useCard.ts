import { useCallback } from "react"
import type { Machines } from "@banda/contract/sidebar"
import {
  awaySince,
  namedIn,
  sameData,
  type Shown,
  useHostsBy,
  useThisNamed,
} from "@banda/core/react"
import { seenNamed } from "@banda/ui/hooks/use-status"
import { type CardModel, cardOf, type CardOf } from "../cards/model"
import { machineOnRow } from "../model/machine-on-row"

/** What of a card its machine says, as the Window's hosts show it. */
type Machine = Pick<CardOf, "machine" | "away" | "stopped" | "unfit">

/**
 * The card `placed` makes (`cardOf`), on whichever machine its Thread is
 * (ADR 0098, decision 18), named as `machineOnRow` gives it from
 * `[machines]` in `sidebar.toml`. This machine appears only when the Person
 * asks. A machine out of reach keeps its last known state, away or
 * stopped, with the time it was last heard. The card is drawn again only
 * as what it says of the machine changes.
 */
export function useCard(
  placed: Omit<CardOf, keyof Machine>,
  { rows, thisToo }: Machines
): CardModel {
  const host = placed.row.host
  const unfitOn = placed.row.listed.unfit === true
  const here = machineOnRow(useThisNamed(thisToo), rows)
  const machineOf = useCallback(
    (hosts: readonly Shown[]): Machine => {
      if (host === undefined) return {}
      const shown = hosts.find((one) => one.name === host)
      const said = namedIn(hosts, host, seenNamed)
      const machine = machineOnRow(said, rows)
      const away = shown && awaySince(shown)
      // Its engine said what this window cannot read (#2026), while it is
      // live: away or stopped, it says so as any machine does.
      const live = shown?.state.state === "live" ? shown.state : undefined
      const unfit = unfitOn &&
        live && {
          bandas: { build: live.build, version: live.version, own: live.own },
          machine: said.name,
        }
      return {
        ...(machine ? { machine } : {}),
        ...(away === undefined ? {} : { away }),
        ...(unfit ? { unfit } : {}),
        ...(shown?.state.state === "stopped" ? { stopped: true } : {}),
      }
    },
    [host, rows, unfitOn]
  )
  const there = useHostsBy(machineOf, sameData)
  return cardOf({
    ...placed,
    ...(host === undefined && here ? { machine: here } : {}),
    ...there,
  })
}
