import { useMachineOf, useReach } from "@banda/core/react"
import { BandaMark, ThreadMark } from "@banda/ui/components/banda-mark"
import { Badge } from "@banda/ui/components/badge"
import { Button } from "@banda/ui/components/button"
import { FadeText } from "@banda/ui/components/fade-text"
import { HeadingCount } from "@banda/ui/components/heading"
import { calledOf, useMember } from "@banda/ui/lib/members"
import { cn } from "@banda/ui/lib/utils"
import { lookOf } from "@banda/ui/status"
import { ChevronDownIcon, PlusIcon, UsersIcon } from "lucide-react"
import { useContext } from "react"
import { rowLook } from "../cards/row"
import type { ArcBlock, ArcCalls, ArcsSay } from "../model/arcs"
import type { Row } from "../model/rows"
import { useInFocus } from "../sources"
import { CardMenu } from "./CardMenu"
import { useOpen } from "./open"
import { useNameField } from "./ThreadRow"
import { pickProps } from "./usePick"
import { ViewContext } from "./view"

/**
 * An Arc's line in the section "Arcs" (ADR 0227, decision 6): its orb,
 * its name, and what of it waits for the Person (`ArcSays`). An Arc whose
 * machine is out of reach is dim. A click, or Enter on the pick, opens it
 * as a Task's card opens its Task (`pane.pick`); a right click opens its
 * menu, the cards' own (`CardMenu`, #3924), whose Rename… opens the field
 * in the line. The Person drags it to its place (`useArcDrag.ts`). Another
 * member's Arc says whose it is at its end (#5370).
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
  const { row, count, unread } = arc
  const { listed } = row
  const away = listed.away === true
  const whose = useWhose(row)
  const field = useNameField(row, "-ml-1.5 h-6 min-w-0 flex-1 text-ui")
  const stopProps = {
    ...pickProps(stop, picked),
    // A row a click goes to, for the pick's Enter (`isRow`).
    "data-arc": listed.id,
    "data-row": "",
    "data-current": current || undefined,
    tabIndex: -1,
    ...rowLook(
      { current },
      // In the hand it is lifted alone (`lifted.ts`): as wide as the
      // sidebar, one tilted or grown would run past the window's edge.
      "flex w-full min-w-0 items-center gap-2 px-2 text-left text-ui outline-none data-carried:scale-100 data-carried:rotate-0",
      away && "text-muted-foreground"
    ),
  }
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
          className="max-w-1/2 shrink-0 truncate text-meta text-muted-foreground"
        >
          {whose}
        </span>
      )}
      <ArcSays count={count} unread={unread} />
    </>
  )
  // Named in place, it is no button: a field stands in none.
  if (field) return <div {...stopProps}>{held}</div>
  return (
    <CardMenu row={row}>
      <button
        type="button"
        {...stopProps}
        // The focus stays where it was: on the list, or in a Pane.
        onMouseDown={(event) => event.preventDefault()}
        onClick={() =>
          open("pane.pick", { project: row.project.id, pane: listed.pane })
        }
      >
        {held}
      </button>
    </CardMenu>
  )
}

/** The one thing a line says of its Arc, and the folded head of them all:
 * how much waits for the Person, its desk's count; with nothing waiting, a
 * dot for what it wrote them unseen. */
export function ArcSays({ count, unread }: Omit<ArcsSay, "calls">) {
  if (count !== undefined)
    return (
      <Badge data-arc-count="" aria-label={`${count} for you`} variant="count">
        {count}
      </Badge>
    )
  return (
    unread && (
      <span
        data-arc-unread=""
        role="img"
        aria-label="Unread"
        className="mx-1 size-1.5 shrink-0 rounded-full bg-muted-foreground"
      />
    )
  )
}

/** Whose the Arc of `row` is, where it is another member's (#5370), as its
 * machine's members see them (`calledOf`). None until it is read, and for
 * one who left. */
function useWhose({ project, listed }: Row): string | undefined {
  const member = useMember(useReach(project.id, listed.host), listed.arc?.of)
  const machine = useMachineOf(project.id, listed.host)?.shown?.named.name
  return member && calledOf(member, machine ?? "this machine")
}

/** The mark of other members' Arcs that call the Person, on the folded
 * line over them: a click on it opens the one that asks, and unfolds
 * nothing. */
export function CallsMark({ calls }: { calls: ArcCalls }) {
  const open = useOpen()
  const { project, listed } = calls.first
  return (
    <span
      data-arc-calls=""
      title={callsSaid(calls)}
      className="flex"
      onClick={(event) => {
        event.stopPropagation()
        open("pane.pick", { project: project.id, pane: listed.pane })
      }}
    >
      <BandaMark
        variant="agent"
        state={calls.mark}
        playful={0}
        className="size-3.5"
      />
    </span>
  )
}

/** What the calls' mark says, in its tip and to a screen reader. */
export const callsSaid = ({ count, first }: ArcCalls): string =>
  count === 1 ? `${first.listed.title} asks you` : `${count} Arcs ask you`

/**
 * "Other members'", the last line of the section "Arcs" (#5370): how many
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
        "flex w-full items-center gap-2 pr-1 pl-2 text-left text-ui text-muted-foreground outline-none hover:text-foreground"
      )}
      // The focus stays where it was: on the list, or in a Pane.
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => view?.toggle(key)}
    >
      <UsersIcon aria-hidden className="size-4 shrink-0" />
      <span className="min-w-0 flex-1 truncate">
        Other members'
        <HeadingCount count={count} />
      </span>
      {calls && <CallsMark calls={calls} />}
      <span aria-hidden className="grid size-5 shrink-0 place-items-center">
        <ChevronDownIcon
          className={cn(
            "size-3.5 transition-[rotate] duration-150 ease-(--ease)",
            !folded && "rotate-180"
          )}
        />
      </span>
    </button>
  )
}

/**
 * A new Arc's draft, the last of the Person's own lines while it is open
 * (#2742, row 73): a click, or Enter on the pick, goes to it.
 */
export function NewArcRow({
  draft,
  stop,
  picked,
}: {
  /** The Pane that holds the draft, by its id. */
  draft: string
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
      data-new-arc="draft"
      data-current={current || undefined}
      tabIndex={-1}
      {...rowLook(
        { current },
        "flex w-full items-center gap-2 px-2 text-left text-ui outline-none",
        !current && "text-muted-foreground hover:text-foreground"
      )}
      // The focus stays where it was: on the list, or in a Pane.
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => open("pane.pick", { entry: draft })}
    >
      <PlusIcon aria-hidden className="size-4 shrink-0" />
      <span className="min-w-0 flex-1 truncate">New Arc</span>
      <span className="text-meta">draft</span>
    </button>
  )
}

/**
 * "+" at the end of the Arcs' head, "New Arc" (ADR 0227, decision 6): it
 * asks for one by its verb, whose page the agents' App opens. A stop of
 * the pick after the head, which Enter clicks.
 */
export function NewArcButton({
  stop,
  picked,
}: {
  /** Its key among the list's stops. */
  stop: string
  picked: boolean
}) {
  const open = useOpen()
  return (
    <Button
      variant="ghost"
      size="icon-row"
      {...pickProps(stop, picked)}
      data-new-arc=""
      tabIndex={-1}
      aria-label="New Arc"
      title="New Arc"
      // On the line of the head's word.
      className="absolute right-1 bottom-0.5 text-muted-foreground"
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => open("new.arc@1")}
    >
      <PlusIcon />
    </Button>
  )
}
