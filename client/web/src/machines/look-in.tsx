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
  useNowOf,
  useShownOf,
} from "@banda/core/react"
import type { FindProps, MenuRow, Source } from "@banda/ui/module"
import { PlayIcon, SettingsIcon } from "lucide-react"
import { useCallback, useContext, useLayoutEffect, useMemo } from "react"
import { useAwakeRow } from "../bar/awake/row"
import { useBandaOf } from "../bar/update/row"
import { useTurnsOn } from "../calls/battery"
import { HERE } from "../calls/stores"
import { openedEngine } from "../settings/write"
import { usePower } from "./power"
import { footWords } from "./words"

/** Machine `host` by its key, or this one with none, looked into. */
export const machineIn = (named: Named, host?: string): Source => ({
  id: `machines.in.${host ?? ""}`,
  label: named.name,
  sift: Infinity,
  Find: host
    ? (props) => <Other {...props} host={host} named={named} />
    : (props) => <Here {...props} named={named} />,
})

type Drawn = Pick<FindProps, "found"> & { named: Named }

function Here({ found, named }: Drawn) {
  const battery = usePower(openedEngine())?.battery
  const turns = useTurnsOn(HERE)
  const awake = useAwakeRow()
  const banda = useBandaOf()
  const rows = useMemo(
    () => [awake, banda.row, settingsOf(named)].filter((row) => !!row),
    [awake, banda.row, named]
  )
  useSays(found, rows, { battery, turns, banda: banda.runs })
  return null
}

function Other({ found, named, host }: Drawn & { host: string }) {
  const shown = useShownOf(host)
  const kept = useContext(HostsContext)
  const state = shown?.state.state
  const live = state === "live"
  const turns = useTurnsOn(host)
  const banda = useBandaOf(host)
  const stands = useNowOf(
    useCallback(
      (now: number) =>
        shown ? footWords(shown, now) : "This machine is no longer listed.",
      [shown]
    ),
    !live
  )
  const stopped = state === "stopped"
  const rows = useMemo(
    () =>
      [
        stopped && startOf(named, () => kept.start(host)),
        banda.row,
        settingsOf(named, host),
      ].filter((row) => !!row),
    [stopped, kept, banda.row, named, host]
  )
  useSays(found, rows, {
    // Away, the last heard is no longer true.
    ...(live ? { battery: shown?.power?.battery, turns } : { stands }),
    banda: banda.runs,
  })
  return null
}

export const startOf = ({ name }: Named, start: () => void): MenuRow => ({
  id: "start",
  title: "Start Banda",
  icon: <PlayIcon />,
  verb: "Start",
  here: async () => {
    start()
    return `Starting Banda on ${name}`
  },
})

export const settingsOf = ({ name }: Named, host?: string): MenuRow => ({
  id: "settings",
  title: `Settings of ${name}`,
  icon: <SettingsIcon />,
  run: (window) =>
    window.run("settings.open", {
      link: host ? `machines/${host}` : "machines",
    }),
})

type Known = {
  battery?: Parameters<typeof batteryWords>[0]
  /** How many of its Tasks work or ask. */
  turns?: number
  /** The version it runs. */
  banda?: string
  /** Why it is not reached. */
  stands?: string
}

/** Says `rows` under what is known. */
function useSays(
  found: FindProps["found"],
  rows: readonly MenuRow[],
  { battery, turns, banda, stands }: Known
) {
  const over = useMemo(
    () => ({ head: <Facts {...{ battery, turns, banda, stands }} /> }),
    [battery, turns, banda, stands]
  )
  useLayoutEffect(() => found(rows, false, over), [found, rows, over])
}

/** What is known, in one line; three numbers stand side by side. */
export function Facts({ battery, turns, banda, stands }: Known) {
  if (!battery || turns === undefined || !banda) {
    const said = [
      stands,
      turns !== undefined && tasksAtWork(turns),
      battery && batteryWords(battery),
      banda && `Banda ${banda}`,
    ].filter(Boolean)
    if (said.length === 0) return null
    return (
      <p className="text-ui text-muted-foreground first-letter:uppercase">
        {said.join(" · ")}
      </p>
    )
  }
  return (
    <dl className="flex gap-2">
      <Fact
        name="Battery"
        value={`${battery.percent}%`}
        about={batteryWords(battery)}
      />
      <Fact name="Tasks at work" value={`${turns}`} />
      <Fact name="Banda" value={banda} />
    </dl>
  )
}

const tasksAtWork = (many: number) =>
  many === 0
    ? "No Tasks at work"
    : `${many} ${many === 1 ? "Task" : "Tasks"} at work`

const Fact = (fact: { name: string; value: string; about?: string }) => (
  <div
    title={fact.about}
    className="min-w-0 flex-1 rounded-control bg-secondary px-3 py-2"
  >
    <dt className="text-meta text-muted-foreground">{fact.name}</dt>
    <dd className="truncate text-ui font-semibold tabular-nums">
      {fact.value}
    </dd>
  </div>
)
