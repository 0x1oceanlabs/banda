/**
 * What the Banda menu looks into of a machine (ADR 0233, decision 4): its
 * battery, what works there and its Banda, and what one does to it from
 * there. This machine has the switch that keeps it awake; another is kept
 * awake on that machine alone (ADR 0097).
 */
import type { Named } from "@banda/contract/machines"
import {
  batteryWords,
  HostsContext,
  type Shown,
  useShownOf,
} from "@banda/core/react"
import { useMinute } from "@banda/ui/hooks/use-now"
import type { FindProps, MenuRow, Over, Source } from "@banda/ui/module"
import { ArrowUpIcon, PlayIcon, SettingsIcon } from "lucide-react"
import { useContext, useLayoutEffect, useMemo } from "react"
import { useAwakeRow } from "../bar/awake/row"
import {
  type KeptUpdates,
  openUpdates,
  useKeptUpdates,
  useMachineUpdates,
} from "../bar/update/heard"
import { type Row, rowOf } from "../bar/update/machines"
import { useTurnsOn } from "../calls/battery"
import { useWorkingHere } from "../calls/stores"
import { openedEngine } from "../settings/write"
import { usePower } from "./power"
import { footWords } from "./words"

/** Machine `host` by its key, or this one with none, looked into. */
export const machineIn = (named: Named, host?: string): Source => ({
  id: `machines.in.${host ?? ""}`,
  label: named.name,
  Find: host
    ? (props) => <Other {...props} host={host} named={named} />
    : (props) => <Here {...props} named={named} />,
})

type Drawn = Pick<FindProps, "found"> & { named: Named }

function Here({ found, named }: Drawn) {
  const battery = usePower(openedEngine())?.battery
  const turns = useWorkingHere()
  const awake = useAwakeRow()
  const update = useUpdate()
  const rows = useMemo(
    () => [...(awake ? [awake] : []), ...machineActs(named, update)],
    [awake, named, update]
  )
  const facts = factsOf({ battery, turns, banda: update.row?.from })
  useSays(found, rows, facts)
  return null
}

function Other({ found, named, host }: Drawn & { host: string }) {
  const shown = useShownOf(host)
  const live = shown?.state.state === "live"
  const turns = useTurnsOn(host)
  const update = useUpdate(host)
  const kept = useContext(HostsContext)
  const now = useMinute()
  const start = useMemo(
    () =>
      shown?.state.state === "stopped" ? () => kept.start(host) : undefined,
    [shown?.state.state, kept, host]
  )
  const rows = useMemo(
    () => machineActs(named, update, host, start),
    [named, update, host, start]
  )
  const facts = factsOf({
    // Away, the last heard is no longer true.
    ...(live && { battery: shown.power?.battery, turns }),
    banda: update.row?.from,
  })
  useSays(found, rows, facts, live ? undefined : standsOf(shown, now))
  return null
}

const standsOf = (shown: Shown | undefined, now: number) =>
  shown ? footWords(shown, now) : "This machine is no longer listed."

type Update = { kept: KeptUpdates; row?: Row }

/** Its Banda, as the bar's widget has it, and that widget to open. */
function useUpdate(host?: string): Update {
  const kept = useKeptUpdates()
  const machine = useMachineUpdates().find((one) => one.host === host)
  const now = useMinute()
  return useMemo(
    () => ({ kept, ...(machine && { row: rowOf(machine, now) }) }),
    [kept, machine, now]
  )
}

type Fact = { name: string; value: string; about?: string }

export function factsOf({
  battery,
  turns,
  banda,
}: {
  battery?: Parameters<typeof batteryWords>[0]
  turns?: number
  banda?: string
}): Fact[] {
  return [
    ...(battery
      ? [
          {
            name: "Battery",
            value: `${battery.percent}%`,
            about: batteryWords(battery),
          },
        ]
      : []),
    ...(turns === undefined
      ? []
      : [{ name: "Tasks at work", value: String(turns) }]),
    ...(banda ? [{ name: "Banda", value: banda }] : []),
  ]
}

/** What is done to a machine beside its switch: Banda started where it is
 * stopped, its update, which the bar's widget does, and its settings. */
export function machineActs(
  { name }: Named,
  { kept, row }: Update,
  host?: string,
  start?: () => void
): MenuRow[] {
  const id = (what: string) => `machines.in.${host ?? ""}.${what}`
  const rows: MenuRow[] = []
  if (start)
    rows.push({
      id: id("start"),
      title: "Start Banda",
      icon: <PlayIcon />,
      verb: "Start",
      here: async () => {
        start()
        return `Starting Banda on ${name}`
      },
    })
  if (row?.to && (row.kind === "ready" || row.kind === "waits"))
    rows.push({
      id: id("update"),
      title: "Update Banda",
      detail: `${row.to} is ready`,
      icon: <ArrowUpIcon />,
      run: () => openUpdates(kept, { host }),
    })
  rows.push({
    id: id("settings"),
    title: `Settings of ${name}`,
    icon: <SettingsIcon />,
    run: (window) =>
      window.run("settings.open", {
        link: host ? `machines/${host}` : "machines",
      }),
  })
  return rows
}

/** Says `rows` under the facts, the same while they say the same. */
function useSays(
  found: FindProps["found"],
  rows: readonly MenuRow[],
  facts: readonly Fact[],
  stands?: string
) {
  const said = JSON.stringify(facts)
  const over = useMemo((): Over => {
    const facts = JSON.parse(said) as Fact[]
    return {
      head: (
        <>
          {stands && <p className="text-ui text-muted-foreground">{stands}</p>}
          {facts.length > 0 && (
            <dl className="flex gap-2">
              {facts.map(({ name, value, about }) => (
                <div
                  key={name}
                  title={about}
                  className="min-w-0 flex-1 rounded-control bg-secondary px-3 py-2"
                >
                  <dt className="text-meta text-muted-foreground">{name}</dt>
                  <dd className="truncate text-ui font-semibold tabular-nums">
                    {value}
                  </dd>
                </div>
              ))}
            </dl>
          )}
        </>
      ),
    }
  }, [said, stands])
  useLayoutEffect(() => found(rows, false, over), [found, rows, over])
}
