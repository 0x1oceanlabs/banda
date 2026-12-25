import { useEngineOf, useMachineOf } from "@banda/core/react"
import { ArcOrb, BandaMark, ThreadMark } from "@banda/ui/components/banda-mark"
import { Badge } from "@banda/ui/components/badge"
import { Button } from "@banda/ui/components/button"
import { FadeText } from "@banda/ui/components/fade-text"
import { useRead } from "@banda/ui/hooks/use-read"
import { calledOf } from "@banda/ui/lib/members"
import { cn } from "@banda/ui/lib/utils"
import { lookOf } from "@banda/ui/status"
import { ChevronDownIcon, PlusIcon, UsersIcon } from "lucide-react"
import { useContext, useMemo } from "react"
import { rowLook } from "../cards/row"
import type { ArcBlock, ArcCalls } from "../model/arcs"
import type { Row } from "../model/rows"
import { sectionKey } from "../model/sections"
import { useInFocus } from "../sources"
import { CardMenu } from "./CardMenu"
import { useOpen } from "./open"
import { useNameField } from "./ThreadRow"
import { pickProps } from "./usePick"
import { ViewContext } from "./view"

/** The fold of the Arcs' folder, in the list's view. */
const FOLD = sectionKey("arcs")

/**
 * An Arc's line in the Arcs' folder (ADR 0187, decision 6; #2742, rows
 * 78, 90 and 91): its orb, its name, the main Arc's bold, and how many
 * of its messages the Person has not seen. The number is its engine's,
 * the folded folder's the lists' sum, with a plus where that is at least
 * so many: the line counts nothing. An Arc whose machine is out of reach
 * is dim. A click, or Enter on the pick, opens it as a Task's card opens
 * its Task (`pane.pick`); a right click opens its menu, the cards' own
 * (`CardMenu`, #3924), whose Rename… opens the field in the line. The
 * folder's first line ends with the chevron that folds it, and every other
 * keeps its room, so the counts stand in one column. While the list hides
 * the Tasks it leads (`[arcs] tasks`, row 17), one that asks the Person
 * shows the loudest one's mark before the count, as a folded Project's
 * header does (#4106); a click on it opens that Task, as its card would.
 * Another member's Arc says whose it is at its end (#5370).
 */
export function ArcRow({
  arc,
  now,
  stop,
  picked,
  current,
}: {
  arc: Extract<ArcBlock, { kind: "arc" }>
  now: number
  /** Its key among the list's stops. */
  stop: string
  picked: boolean
  /** It is the Task in focus. */
  current: boolean
}) {
  const open = useOpen()
  const view = useContext(ViewContext)
  const { row, count, partial, folds, calls } = arc
  const { listed } = row
  const away = listed.away === true
  const said = count !== undefined || partial
  const whose = useWhose(row)
  const field = useNameField(
    row,
    "-ml-1.5 h-6 min-w-0 flex-1 text-ui font-normal"
  )
  const stopProps = {
    ...pickProps(stop, picked),
    // A row a click goes to, for the pick's Enter (`isRow`).
    "data-arc": listed.id,
    "data-row": "",
    "data-current": current || undefined,
    tabIndex: -1,
    // Heard after its name, which stays the Arc's.
    "aria-description": calls && callsSaid(calls),
    className: cn(
      "flex min-h-7 min-w-0 flex-1 items-center gap-2 rounded-control px-2 text-left text-ui outline-none",
      away && "text-muted-foreground",
      listed.arc?.main && "font-semibold"
    ),
  }
  // Named in place, it is no button: a field stands in none.
  const held = (
    <>
      <ThreadMark
        listed={listed}
        {...lookOf(listed, now)}
        current={current}
        className={away ? "opacity-40" : undefined}
      />
      {field ?? (
        <FadeText tip={listed.title} className="min-w-0 flex-1">
          {listed.title}
        </FadeText>
      )}
      {whose && (
        <span
          data-arc-of=""
          className="max-w-1/2 shrink-0 truncate text-meta font-normal text-muted-foreground"
        >
          {whose}
        </span>
      )}
      {calls && <CallsMark calls={calls} />}
      {said && (
        <Badge
          data-arc-count=""
          aria-label={`${count ?? 0}${partial ? " or more" : ""} unread`}
          variant="count"
        >
          {count ?? 0}
          {partial && "+"}
        </Badge>
      )}
    </>
  )
  const line = (
    <div {...rowLook({ current }, "group/arc flex items-center gap-1 pr-1")}>
      {field ? (
        <div {...stopProps}>{held}</div>
      ) : (
        <button
          type="button"
          {...stopProps}
          // The focus stays where it was: on the list, or in a Pane.
          onMouseDown={(event) => event.preventDefault()}
          onClick={(event) => {
            // On its calls' mark, the Task that asks; else the Arc.
            const { project, listed: to } =
              calls &&
              event.target instanceof Element &&
              event.target.closest("[data-arc-calls]")
                ? calls.first
                : row
            open("pane.pick", { project: project.id, pane: to.pane })
          }}
        >
          {held}
        </button>
      )}
      {folds === undefined ? (
        <span aria-hidden className="size-5 shrink-0" />
      ) : (
        <Button
          variant="ghost"
          size="icon-row"
          tabIndex={-1}
          aria-expanded={!folds}
          aria-label="The Arcs under it"
          title="The Arcs under it"
          data-arc-fold=""
          className="shrink-0 text-muted-foreground"
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => view?.toggle(FOLD)}
        >
          <FoldIcon folded={folds} />
        </Button>
      )}
    </div>
  )
  return field ? line : <CardMenu row={row}>{line}</CardMenu>
}

/** Whose the Arc of `row` is, where it is another member's (#5370), as its
 * machine's members see them (`calledOf`). None while it is not read, for
 * one who left, and while that machine is out of reach. */
function useWhose({ project, listed }: Row): string | undefined {
  const of = listed.arc?.of
  const engineOf = useEngineOf()
  const machine = useMachineOf(project.id, listed.host)?.shown?.named.name
  let engine: ReturnType<typeof engineOf> | undefined
  try {
    if (of) engine = engineOf(project.id, listed.pane)
  } catch {
    // Its machine is away.
  }
  const members = useRead(
    useMemo(
      () => (engine ? () => engine.call("members.list", {}) : null),
      [engine]
    )
  )
  if (members.state !== "ready") return undefined
  const member = members.value.find((one) => one.person === of)
  return member && calledOf(member, machine ?? "this machine")
}

/** The mark of what calls the Person under a line of the folder. */
const CallsMark = ({ calls }: { calls: ArcCalls }) => (
  <span data-arc-calls="" title={callsSaid(calls)} className="flex">
    <BandaMark
      variant="agent"
      state={calls.mark}
      playful={0}
      className="size-3.5"
    />
  </span>
)

/** What an Arc's calls' mark says, in its tip and to a screen reader. */
const callsSaid = ({ count, first }: ArcCalls): string =>
  count === 1 ? `${first.listed.title} asks you` : `${count} Tasks ask you`

/**
 * "Other members'", the last line of the Arcs' folder (#5370): how many
 * Arcs its machines' other members have. A click, or Enter on the pick,
 * shows them after it, each a line with whose it is, and hides them.
 */
export function OthersRow({
  others,
  stop,
  picked,
}: {
  others: Extract<ArcBlock, { kind: "arc-others" }>
  /** Its key among the list's stops. */
  stop: string
  picked: boolean
}) {
  const view = useContext(ViewContext)
  const { key, count, folded, calls } = others
  return (
    <button
      type="button"
      {...pickProps(stop, picked)}
      aria-expanded={!folded}
      aria-description={calls && callsSaid(calls)}
      data-group={key}
      tabIndex={-1}
      {...rowLook(
        {},
        "flex min-h-7 w-full items-center gap-2 pr-1 pl-2 text-left text-ui text-muted-foreground outline-none hover:text-foreground"
      )}
      // The focus stays where it was: on the list, or in a Pane.
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => view?.toggle(key)}
    >
      <UsersIcon aria-hidden className="size-4 shrink-0" />
      <span className="min-w-0 flex-1 truncate">Other members' · {count}</span>
      {calls && <CallsMark calls={calls} />}
      <span aria-hidden className="grid size-5 shrink-0 place-items-center">
        <FoldIcon folded={folded} />
      </span>
    </button>
  )
}

/** The chevron of what folds in the folder. */
const FoldIcon = ({ folded }: { folded: boolean }) => (
  <ChevronDownIcon
    className={cn(
      "size-3.5 transition-[rotate] duration-150 ease-(--ease)",
      !folded && "rotate-180"
    )}
  />
)

/**
 * "New Arc", the last of the Person's own lines in the Arcs' folder (#2742, row 73): a click,
 * or Enter on the pick, asks for one by its verb, whose page the agents'
 * App opens. While one is a `draft` the line says so, and goes to it.
 * The `first` Arc's line is "Arc", with its orb, as the main Arc's line
 * will be once its first message made it (#3892).
 */
export function NewArcRow({
  draft = "",
  first = false,
  stop,
  picked,
}: {
  /** The Pane that holds the draft, by its id. */
  draft?: string
  first?: boolean
  /** Its key among the list's stops. */
  stop: string
  picked: boolean
}) {
  const open = useOpen()
  const current = useInFocus(draft)
  return (
    <button
      type="button"
      {...pickProps(stop, picked)}
      data-new-arc={first ? "first" : ""}
      data-current={current || undefined}
      tabIndex={-1}
      {...rowLook(
        { current },
        "flex w-full items-center gap-2 px-2 text-left text-ui outline-none",
        first ? "font-semibold" : "text-muted-foreground hover:text-foreground",
        current && "text-foreground"
      )}
      // The focus stays where it was: on the list, or in a Pane.
      onMouseDown={(event) => event.preventDefault()}
      onClick={() =>
        draft ? open("pane.pick", { entry: draft }) : open("new.arc@1")
      }
    >
      {first ? (
        <ArcOrb />
      ) : (
        <PlusIcon aria-hidden className="size-4 shrink-0" />
      )}
      <span className="min-w-0 flex-1 truncate">
        {first ? "Arc" : "New Arc"}
      </span>
      {draft && !first && <span className="text-meta">draft</span>}
    </button>
  )
}
