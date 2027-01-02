/**
 * A machine's Banda as the Banda menu has it inside that machine (ADR 0233,
 * decision 4): what it runs, and the row that leads to the bar's widget,
 * which does the update, where one is in place.
 */
import { useMinute } from "@banda/ui/hooks/use-now"
import type { MenuRow } from "@banda/ui/module"
import { ArrowUpIcon } from "lucide-react"
import { useMemo } from "react"
import { openUpdates, useKeptUpdates, useMachineUpdates } from "./heard"
import { type Row, rowOf } from "./machines"

/** Of machine `host` by its key, or this one with none. */
export function useBandaOf(host?: string): { runs?: string; row?: MenuRow } {
  const kept = useKeptUpdates()
  const machine = useMachineUpdates().find((one) => one.host === host)
  const now = useMinute()
  return useMemo(() => {
    const said = machine && rowOf(machine, now)
    const open = () => openUpdates(kept, { host })
    return { runs: said?.from, row: said && updateRow(said, open) }
  }, [kept, machine, now, host])
}

/** None while no update is in place there. */
export function updateRow(
  { kind, to, why }: Pick<Row, "kind" | "to" | "why">,
  open: () => void
): MenuRow | undefined {
  if (!to || (kind !== "ready" && kind !== "waits")) return undefined
  return {
    id: "update",
    title: "Update Banda",
    detail: [`${to} is ready`, why].filter(Boolean).join(" · "),
    icon: <ArrowUpIcon />,
    run: open,
  }
}
