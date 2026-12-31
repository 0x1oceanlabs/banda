/**
 * Where a Task works: its Project and its machine, as one part of the
 * Window (#5779). It draws their signs, 16 in a Task's head and 14 in a
 * row of the list, and one card for both as the pointer rests on either:
 * what Project it is, and what machine and how that stands, this one too.
 * The card is read only. What the machine is its engine says, asked as
 * the card opens while the machine is live; out of reach, the card says
 * only what still holds. Its model, build, address and why it stays awake
 * are in Settings → Machines. The signs take no focus: a screen reader
 * hears them said.
 *
 * The rows of a list share one card (`WhereCard`), as its cut texts share
 * one tooltip: a card each made a list of a hundred slower to draw
 * (#5784).
 */
import {
  createContext,
  type ReactNode,
  type SyntheticEvent,
  useCallback,
  useContext,
  useMemo,
  useState,
} from "react"
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { Named } from "@banda/contract/machines"
import {
  createHoverCardHandle,
  HoverCard,
  HoverCardContent,
  HoverCardTrigger,
} from "@banda/ui/components/hover-card"
import { MachineIcon, MachineMark } from "@banda/ui/components/machine-icon"
import {
  NOT_TRUSTED,
  ProjectSign,
  UNTRUSTED,
} from "@banda/ui/components/project-sign"
import { useRead } from "@banda/ui/hooks/use-read"
import { seenNamed } from "@banda/ui/hooks/use-status"
import { beside } from "@banda/ui/lib/beside"
import { isNoProject, projectLabel } from "@banda/ui/lib/projects"
import { cn } from "@banda/ui/lib/utils"
import {
  HERE,
  HostsContext,
  reachWords,
  sameData,
  type Shown,
  useAwayFor,
  useMachineOf,
  useNamedOf,
  useThisNamed,
  useWaitingFor,
} from "@banda/core/react"
import type { Lists } from "@banda/ui/pane"
import { itemIn, useItems } from "../calls/stores"
import { useLookSidebar } from "../look"
import { tilde } from "../settings/whose"
import { usePower } from "./power"
import { factsWords, whereWhy, whereWords } from "./words"

/** Where a Task works, as its card says it. */
export type Place = {
  project: ProjectId
  /** Its Project; none while no list the Window has names it. */
  summary: ProjectSummary | undefined
  /** The machine its Pane or its row names, by its key in `hosts.toml`;
   * the directory says which one it is (`useMachineOf`). */
  host?: string
  /** The Copy of the Project's folder it works in, by its name. */
  copy?: string
  /** The Arc that leads it, and whether that Arc is away. */
  leader?: { name: string; away: boolean }
}

const stop = (event: SyntheticEvent) => event.stopPropagation()
const ALONE = {
  onClick: stop,
  onDoubleClick: stop,
  onContextMenu: stop,
  onMouseDown: stop,
  onPointerDown: stop,
}

/** The one card of the signs inside a `WhereCard`. */
const Card = createContext<
  ReturnType<typeof createHoverCardHandle<Place>> | undefined
>(undefined)

/** The card the signs inside it share, one for them all. */
export function WhereCard({
  edge,
  children,
}: {
  /** What it stands beside, so it covers no row (`beside`); none, it
   * opens under the signs. */
  edge?: string
  children: ReactNode
}) {
  const [card] = useState(() => createHoverCardHandle<Place>())
  // One anchor for each signs the pointer comes to, so the card goes along
  // from row to row: Base UI reads one that is a function once an opening,
  // and places the card again at each new one.
  const [anchor, setAnchor] = useState<ReturnType<typeof beside>>()
  return (
    <Card value={card}>
      {children}
      <HoverCard
        handle={card}
        onOpenChange={(open, { trigger }) => {
          if (open && trigger && edge) setAnchor(beside(trigger, edge))
        }}
      >
        {({ payload: place }) => (
          <HoverCardContent
            {...(edge
              ? {
                  anchor,
                  side: "right",
                  align: "start",
                  alignOffset: -10,
                }
              : { side: "bottom", align: "end" })}
            className="w-auto max-w-96 min-w-60 divide-y p-0"
            // It is read only, and stands in the list or the head it is
            // of: a press in it, as to select the folder, is not one on
            // them.
            {...ALONE}
          >
            {place && <Facts place={place} />}
          </HoverCardContent>
        )}
      </HoverCard>
    </Card>
  )
}

type Signs = {
  place: Place
  /** 16 in a head, as its buttons' signs; 14 in a row. */
  size: 14 | 16
  /** Draws its Project's sign. */
  project?: boolean
  /** Draws this machine's sign. */
  machine?: Named
  /** With its name beside it, cut at 64 px. */
  named?: boolean
  /** Why the machine is out of reach: its sign is dim, and says it to a
   * screen reader. A row out of reach is dim whole, and says it itself. */
  why?: string
}

/** The signs of `place` that are asked for, with their card: the one of
 * the `WhereCard` they stand in, else their own. */
export function Where(signs: Signs) {
  const drawn = <Signs {...signs} />
  return useContext(Card) ? drawn : <WhereCard>{drawn}</WhereCard>
}

function Signs({
  place,
  size,
  project = false,
  machine,
  named = false,
  why,
}: Signs) {
  const { summary } = place
  return (
    <HoverCardTrigger
      handle={useContext(Card)}
      payload={place}
      delay={400}
      render={
        <span
          data-where=""
          data-machine-card={machine && place.host}
          className="flex shrink-0 items-center gap-2"
        />
      }
    >
      {project && summary && (
        <span
          role="img"
          aria-label={projectSaid(summary)}
          className="flex shrink-0"
        >
          <ProjectSign project={summary} size={size} tip={false} />
        </span>
      )}
      {machine && (
        <span
          // Its name beside it says it, where drawn.
          {...(!named && {
            role: "img",
            "aria-label": why ? `${machine.name} · ${why}` : machine.name,
          })}
          className={cn("flex shrink-0", why && "opacity-55")}
        >
          {named ? (
            <MachineMark named={machine} form="compact" size={size} />
          ) : (
            <MachineIcon
              icon={machine.icon}
              size={size}
              className="text-muted-foreground"
            />
          )}
        </span>
      )}
    </HoverCardTrigger>
  )
}

/** A Project as its sign says it to a screen reader. */
const projectSaid = (project: ProjectSummary) =>
  untrusted(project)
    ? `${projectLabel(project)}, ${NOT_TRUSTED.toLowerCase()}`
    : projectLabel(project)

const untrusted = (project: ProjectSummary) =>
  !project.trusted && !isNoProject(project)

/** The machine a Pane's header names: `there`, another; else this one,
 * where the Person asked for it (ADR 0095, decision 4). */
export function useHeaderNamed(project: ProjectId, host: string | undefined) {
  const there = useNamedOf(project, host)
  const here = useThisNamed(useLookSidebar().machines.thisToo)
  return { there, named: there ?? here }
}

/** Both signs at the end of the head of `item`, a Task or an Arc (#5716);
 * the machine's alone where the place has no `summary`, as New's. An Arc's has no
 * Project's sign (#5597), but in a Copy, which only its card says
 * (#5840). */
export function HeadWhere({
  place: pane,
  item,
}: {
  /** As the Pane says it: its Copy once the Pane has read its Task. */
  place: Place
  item: string | null
}) {
  const listed = useItems(
    useCallback(
      (lists: Lists) => {
        const at = item === null ? undefined : itemIn(lists, pane.project, item)
        return { copy: at?.copy, arc: at?.arc !== undefined }
      },
      [pane.project, item]
    ),
    sameData
  )
  const copy = pane.copy ?? listed.copy
  const place = { ...pane, copy }
  const project =
    place.summary !== undefined && (!listed.arc || copy !== undefined)
  const { there, named } = useHeaderNamed(place.project, place.host)
  const shown = useMachineOf(place.project, place.host)?.shown
  if (!project && !named) return null
  const why = there && shown && reachWords(shown.name, shown, seenNamed)
  return (
    <Where
      place={place}
      size={16}
      project={project}
      machine={named}
      why={why}
    />
  )
}

/** What the card says, read only while it is open. */
function Facts({ place }: { place: Place }) {
  const at = useMachineOf(place.project, place.host)
  const { summary, copy, leader } = place
  return (
    <>
      {summary && (
        <Part
          of="project"
          sign={<ProjectSign project={summary} tip={false} />}
          name={projectLabel(summary)}
        >
          <p className="font-mono wrap-anywhere">{tilde(summary.folder)}</p>
          {copy && (
            <p className="wrap-anywhere">
              In a copy, <span className="font-mono">{copy}</span>
            </p>
          )}
          {untrusted(summary) && <p>{UNTRUSTED}</p>}
          {leader && (
            <p>
              {leader.name} leads it{leader.away && ", away"}
            </p>
          )}
        </Part>
      )}
      {at?.shown && <Machine shown={at.shown} />}
    </>
  )
}

/** The machine's part, as the Window shows it now. */
function Machine({ shown }: { shown: Shown }) {
  const kept = useContext(HostsContext)
  const { name: key, named, state } = shown
  const live = state.state === "live"
  const read = useMemo(
    () => (live ? () => kept.engine(key).call("machines.get", {}) : null),
    [kept, key, live]
  )
  const naming = useRead(read)
  const own = usePower(key === HERE && live ? kept.engine(key) : undefined)
  const battery = (shown.power ?? own)?.battery
  // By the Window's one clock, as the pill says it.
  const away = useAwayFor(shown)
  const waits = useWaitingFor(key).length
  const system = naming.state === "ready" && factsWords([naming.value.system])
  const line = live
    ? [system, battery && `battery ${battery.percent}%`]
    : [whereWhy(shown), waits > 0 && `${waits} waiting`]
  const words = line.filter(Boolean).join(" · ")
  return (
    <Part
      of="machine"
      sign={
        <MachineIcon
          icon={named.icon}
          size={16}
          className={cn("text-muted-foreground", !live && "opacity-55")}
        />
      }
      name={named.name}
      end={whereWords(shown, away)}
    >
      {words && <p className="wrap-anywhere">{words}</p>}
    </Part>
  )
}

/** One of the card's two parts: a sign, a name, how it stands at the
 * end, and its quiet lines under the name. */
function Part({
  of,
  sign,
  name,
  end,
  children,
}: {
  of: "project" | "machine"
  sign: ReactNode
  name: string
  end?: string
  children: ReactNode
}) {
  return (
    <div
      role="group"
      aria-label={`${name} facts`}
      data-where-part={of}
      className="grid grid-cols-[1rem_1fr] gap-x-2 gap-y-1 p-3 text-meta text-muted-foreground"
    >
      <span className="flex h-5 items-center">{sign}</span>
      <div className="flex min-w-0 items-baseline gap-4">
        <span className="min-w-0 truncate text-ui font-medium text-foreground">
          {name}
        </span>
        {end && <span className="ml-auto shrink-0 tabular-nums">{end}</span>}
      </div>
      <div className="col-start-2 flex min-w-0 flex-col gap-1 empty:hidden">
        {children}
      </div>
    </div>
  )
}
