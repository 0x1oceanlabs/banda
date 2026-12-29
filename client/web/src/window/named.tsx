/**
 * Another machine's name and icon in the Tiling's Slot `pane.header`
 * (ADR 0095, decision 7): a Pane of a Project another host has names it
 * after its Project, as the Window's hosts know it, and this machine's
 * only where the Person asked (decision 4); and while the Pane
 * cannot reach that machine, the pill under the header says so, by its
 * icon. No App owns the machines, so it is the Window's own part of the
 * Slot.
 */
import { Badge } from "@banda/ui/components/badge"
import type { ProjectId } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import { MachineIcon, MachineMark } from "@banda/ui/components/machine-icon"
import { seenNamed } from "@banda/ui/hooks/use-status"
import { cn } from "@banda/ui/lib/utils"
import { paneHost, type PaneState } from "@banda/ui/pane"
import type { Filler, HeaderProps } from "@banda/ui/slots"
import { PlayIcon, RotateCwIcon } from "lucide-react"
import { useContext } from "react"
import {
  HostsContext,
  reachWords,
  type Shown,
  useAwayFor,
  useMachineOf,
  useNamedOf,
  useSaidWaiting,
  useThisNamed,
  useWaitingFor,
} from "@banda/core/react"
import { useUpdateThere } from "../bar/update/heard"
import { showsOf } from "../registry"
import { useLookSidebar } from "../look"

/** A pill over the top of a Pane, and its one button. */
const PILL = "max-w-full min-w-0 shrink gap-1.5"
const PILL_BUTTON =
  "-mx-1 -my-0.5 inline-flex shrink-0 items-center gap-1 rounded-full px-1 py-0.5 font-medium text-foreground outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50 dark:hover:bg-muted/50"

/** The machine a Pane's header names: `there`, another; else this one,
 * where the Person asked for it (ADR 0095, decision 4). */
function useHeaderNamed(project: ProjectId, pane: PaneState) {
  const there = useNamedOf(project, paneHost(pane))
  const here = useThisNamed(useLookSidebar().machines.thisToo)
  return { there, named: there ?? here }
}

function Named({ project, pane }: { project: ProjectId; pane: PaneState }) {
  const { named } = useHeaderNamed(project, pane)
  return named ? <MachineMark named={named} form="full" /> : null
}

/** The same machine as its sign alone, at the end of the card's head
 * (#5716): its name under the pointer, and why it is out of reach where
 * it is. */
function Sign({ project, pane }: { project: ProjectId; pane: PaneState }) {
  const { there, named } = useHeaderNamed(project, pane)
  const shown = useMachineOf(project, paneHost(pane))?.shown
  if (!named) return null
  const why = there && shown && reachWords(shown.name, shown, seenNamed)
  const says = why ? `${named.name} · ${why}` : named.name
  return (
    <span role="img" aria-label={says} title={says} className="flex shrink-0">
      <MachineIcon icon={named.icon} size={16} />
    </span>
  )
}

/**
 * The pill over the top of a Pane on host `shown` while the Pane cannot
 * reach it: its icon and the window's words for its state (`reachWords`).
 * Away, it says for how long after them, by the Window's one clock
 * (`useAwayFor`), so every pill and card says the same; a screen reader
 * hears the state as it changes, not each minute. Stopped, it has Start,
 * which starts Banda there: the Person's click alone, as no action does,
 * so no Agent reaches it. Away, it has Try again, which starts the next
 * go at that machine at once. It takes the pointer only while it has one,
 * so it never blocks the Pane under it otherwise. It counts what waits
 * for that machine on this device, from every Thread (ADR 0105, Q3);
 * none where a line in its Pane says them all, `lined`: the Item whose
 * line it is says so (`useSayWaiting`), as an Arc's chat where it
 * stopped, and every one is that Item's (#3911).
 */
export function MachinePill({
  shown,
  onStart,
  lined,
}: {
  shown: Shown
  onStart: () => void
  lined?: { project: ProjectId; item: string }
}) {
  const long = useAwayFor(shown)
  const waits = useWaitingFor(shown.name)
  const words = reachWords(shown.name, shown, seenNamed)
  if (!words) return null
  const stopped = shown.state.state === "stopped"
  const away = shown.state.state === "away"
  const said =
    lined !== undefined &&
    waits.every(
      ({ project, item }) => project === lined.project && item === lined.item
    )
  const waiting = said ? 0 : waits.length
  return (
    <Badge
      variant="pill"
      render={<p />}
      data-machine-pill={shown.name}
      className={cn(PILL, (stopped || away) && "pointer-events-auto")}
    >
      <MachineIcon icon={shown.named.icon} />
      <span className="min-w-0 truncate">
        <span role="status">{words}</span>
        {long && ` · ${long}`}
        {waiting > 0 && (
          <>
            {" · "}
            <span className="text-foreground">{waiting} waiting</span>
          </>
        )}
      </span>
      {stopped && (
        <>
          <span aria-hidden>·</span>
          <button type="button" className={PILL_BUTTON} onClick={onStart}>
            <PlayIcon className="size-3" />
            Start
          </button>
        </>
      )}
      {away && (
        <button
          type="button"
          className={PILL_BUTTON}
          aria-label="Try again"
          title="Try again"
          onClick={onStart}
        >
          <RotateCwIcon className="size-3" />
        </button>
      )}
    </Badge>
  )
}

/** The pill of a Pane of `project` whose args name host `named`, by the
 * machine it is on as the Window shows it now, this one too (ADR 0124);
 * none before the Window knows that machine. While the Pane reaches a
 * machine of another build that has a newer Banda in place, it says so
 * and offers its update (ADR 0120, decision 7). */
function Pill({ project, pane }: { project: ProjectId; pane: PaneState }) {
  const kept = useContext(HostsContext)
  // A line of the Item it shows may say what waits for it (#3911).
  const shows = showsOf(pane)
  const lined = useSaidWaiting(project, shows)
  const shown = useMachineOf(project, paneHost(pane))?.shown
  const update = useUpdateThere(shown?.name)
  if (!shown) return null
  if (update)
    return (
      <Badge
        variant="pill"
        render={<p />}
        data-machine-pill={shown.name}
        className={cn(PILL, "pointer-events-auto")}
      >
        <MachineIcon icon={shown.named.icon} />
        <span role="status" className="min-w-0 truncate">
          {shown.named.name} runs another build
        </span>
        <span aria-hidden>·</span>
        <button type="button" className={PILL_BUTTON} onClick={update}>
          Update {shown.named.name}
        </button>
      </Badge>
    )
  return (
    <MachinePill
      shown={shown}
      onStart={() => kept.start(shown.name)}
      {...(lined && shows ? { lined: { project, item: shows } } : {})}
    />
  )
}

/** "Update arc", under "Not on arc yet" on a Pane whose App arc's build
 * lacks, while arc has a newer Banda in place (ADR 0120, decision 7). */
function Update({ project, pane }: { project: ProjectId; pane: PaneState }) {
  const shown = useMachineOf(project, paneHost(pane))?.shown
  const update = useUpdateThere(shown?.name)
  return shown && update ? (
    <Button variant="outline" size="sm" onClick={update}>
      Update {shown.named.name}
    </Button>
  ) : null
}

/** Where the Person writes to another machine, it is named: in the
 * header, and in the pill while the Pane cannot reach it. */
function MachineHeader({ at, project, pane }: HeaderProps) {
  switch (at) {
    case "project":
      return <Named project={project} pane={pane} />
    case "end":
      return <Sign project={project} pane={pane} />
    case "pill":
      return <Pill project={project} pane={pane} />
    case "absent":
      return <Update project={project} pane={pane} />
    default:
      return null
  }
}

export const machineHeader: Filler<"pane.header"> = {
  id: "window.machine",
  slot: "pane.header",
  Fill: MachineHeader,
}
