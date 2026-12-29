import { useMachineOf, useReach } from "@banda/core/react"
import { ThreadMark } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { HeadingCount } from "@banda/ui/components/heading"
import { calledOf, useMember } from "@banda/ui/lib/members"
import { cn } from "@banda/ui/lib/utils"
import { ChevronDownIcon, PlusIcon, UsersIcon } from "lucide-react"
import { useContext } from "react"
import { CardTitle } from "../cards/parts"
import { rowLook } from "../cards/row"
import { type ArcBlock, type ArcCalls, callSaid } from "../model/arcs"
import type { Row } from "../model/rows"
import { useInFocus } from "../sources"
import { CardMenu } from "./CardMenu"
import { useOpen } from "./open"
import { useNameField } from "./ThreadRow"
import { pickProps } from "./usePick"
import { ViewContext } from "./view"

/**
 * An Arc's line in the section "Arcs" (ADR 0227, decision 6): its face
 * and its name, which speak as a Task's row does: the face by its look,
 * the name at 500 where the Arc calls the Person. An Arc whose machine is
 * out of reach is dim, as a card. A click, or Enter on the pick, opens it
 * as a Task's card opens its Task (`pane.pick`); a right click opens its
 * menu, the cards' own (`CardMenu`, #3924), whose Rename… opens the field
 * in the line. The Person drags it to its place (`useArcDrag.ts`). Another
 * member's Arc says whose it is at its end (#5370).
 */
export function ArcRow({
  arc,
  stop,
  picked,
  current,
}: {
  arc: Extract<ArcBlock, { kind: "arc" }>
  /** Its key among the list's stops. */
  stop: string
  picked: boolean
  /** It is the Task in focus. */
  current: boolean
}) {
  const open = useOpen()
  const { row, look, calls } = arc
  const { listed } = row
  const said = calls ? callSaid(arc) : undefined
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
      listed.away && "opacity-55"
    ),
  }
  const held = (
    <>
      <span title={said} className="flex shrink-0">
        <ThreadMark listed={listed} {...look} current={current} />
      </span>
      {field ?? (
        <CardTitle title={listed.title} tip={listed.title} strong={calls} />
      )}
      {whose && (
        <span
          data-arc-of=""
          className="ml-auto max-w-1/2 shrink-0 truncate text-meta text-muted-foreground"
        >
          {whose}
        </span>
      )}
    </>
  )
  // Named in place, it is no button: a field stands in none.
  if (field) return <div {...stopProps}>{held}</div>
  return (
    <CardMenu row={row}>
      <button
        type="button"
        {...stopProps}
        aria-description={said}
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

/** Whose the Arc of `row` is, where it is another member's (#5370), as its
 * machine's members see them (`calledOf`). None until it is read, and for
 * one who left. */
function useWhose({ project, listed }: Row): string | undefined {
  const member = useMember(useReach(project.id, listed.host), listed.arc?.of)
  const machine = useMachineOf(project.id, listed.host)?.shown?.named.name
  return member && calledOf(member, machine ?? "this machine")
}

/** The face of the loudest of the Arcs that call the Person from under a
 * folded line, on that line: a click on it opens that Arc, and unfolds
 * nothing. */
export function CallsMark({ calls }: { calls: ArcCalls }) {
  const open = useOpen()
  const { row, look } = calls[0]
  return (
    <span
      data-arc-calls=""
      title={callsSaid(calls)}
      className="flex"
      onClick={(event) => {
        event.stopPropagation()
        open("pane.pick", { project: row.project.id, pane: row.listed.pane })
      }}
    >
      <ThreadMark listed={row.listed} {...look} className="size-3.5" />
    </span>
  )
}

/** What the calls' face says, in its tip and to a screen reader: each Arc
 * that calls, the loudest first. */
export const callsSaid = (calls: ArcCalls): string =>
  calls.map((line) => `${line.row.listed.title}: ${callSaid(line)}`).join(", ")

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
 * asks for one by its verb, whose page the agents' App opens; while a
 * draft is open it goes back to that one. A stop of the pick after the
 * head, which Enter clicks.
 */
export function NewArcButton({
  draft,
  stop,
  picked,
}: {
  /** The Pane that holds the open draft, by its id. */
  draft: string | undefined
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
      onClick={() =>
        draft ? open("pane.pick", { entry: draft }) : open("new.arc@1")
      }
    >
      <PlusIcon />
    </Button>
  )
}
