/**
 * Thread details (ADR 0034, decision 4): the card of rows the modules
 * give, as T3 Code's, Threads' Slot `thread.details`, which it reads here
 * alone. It sits at the Thread's top right when the Thread is wide enough
 * to hold it beside the messages, open until the Person hides it; when
 * narrower, it opens in a popover under its button. The button is in the
 * Thread's header, and Ctrl+Shift+B does the same. Beside the messages
 * in a Pane too narrow to keep them centred, they move left for it
 * (`DETAILS_CHAT_LEFT`, which the Thread sets as `--chat-left`); a module's key may ask
 * the focused Thread's card to show with a part of its rows open
 * (`agents.task.details`).
 *
 * Where the frame gives the Thread a place beside it (`Aside`, the new
 * window's card: the side panel's first tab; #2742, row 44), the same
 * card is drawn there and nowhere else, and its button asks the frame to
 * show it or to put it back (`placeOf`).
 *
 * Its first section is the Task's Plan (ADR 0163), Threads' own. Where
 * the card is not beside the messages, its button says how far the Plan
 * is, "2/5", in the attention's colour while a step waits for the Person.
 *
 * In the new window each section has a head that folds it
 * (`DetailsSection`; #2742, rows 45, 47 and 48), in the order the Person
 * put them (`sections.tsx`), an Arc's own two before the Plan; the
 * card beside the messages looks as the composer does and grows down to
 * its bottom line; and what the session read is not in it.
 */
import { type ReactNode, type RefObject, useState } from "react"
import type { JsonValue } from "@banda/contract"
import { useHere } from "@banda/core/react"
import {
  AGENTS_FILE,
  type ListedThread,
  type SessionTold,
  type TaskStep,
} from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import {
  type AsidePlace,
  InAside,
  InHeader,
  useAside,
} from "@banda/ui/components/pane-header"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import {
  DETAILS_CARD as CARD,
  DETAILS_GAP as GAP,
  DETAILS_BESIDE,
  type DetailsProps,
} from "@banda/ui/components/thread-details"
import { ScrollArea } from "@banda/ui/components/scroll-area"
import { type Filler, useSlot } from "@banda/ui/slots"
import { useWiderThan } from "@banda/ui/hooks/use-wider-than"
import { useFile } from "@banda/ui/lib/look"
import { cn } from "@banda/ui/lib/utils"
import { SquareMenuIcon } from "lucide-react"
import { Hears, Spent } from "./ArcDetails"
import { DetailsSections } from "./sections"
import type { ThreadState } from "./state"
import { TaskPlan } from "./TaskPlan"
import { Told } from "./Told"
import { progress } from "./plan"

/** The Plan's section, by its id. */
const PLAN = "agents.plan"

/** Whether `pane` is wide enough to hold the card beside the messages,
 * kept current. */
export function useWide(pane: RefObject<HTMLElement | null>): boolean {
  return useWiderThan(pane, DETAILS_BESIDE)
}

/**
 * The frame's place for the card, where the Thread takes it: one on
 * screen always, as the side panel beside the Thread; one not on screen,
 * as that panel hidden, only where the Thread has no room for the card
 * beside its messages, so its button asks the frame for the place. Else
 * none, as where no frame gives one: the Thread then draws the card
 * itself, beside its messages or in a popover, and keeps whether it
 * shows.
 */
export function placeOf(
  aside: AsidePlace | null,
  wide: boolean
): AsidePlace | null {
  return aside && (aside.element || !wide) ? aside : null
}

/**
 * The card's one switch: whether it shows, and the way to show or hide
 * it, which its button, Ctrl+Shift+B and an App's key all take. Where the
 * Thread takes its frame's place (`placeOf`), the place says whether it
 * is in front, and is asked; else, wide, the Pane keeps it (`kept` and
 * `keep`, its arg `details`), and narrow, it is popped open for a moment.
 */
export function useDetailsSwitch(
  wide: boolean,
  kept: boolean,
  keep: (shown: boolean) => void,
  /** What the card is drawn of; none where the Thread draws no card, as
   * one in no Project. A Thread with no card takes no place, so no key
   * shows an empty one. */
  of: { plan: TaskStep[]; told?: SessionTold; arc: boolean } | null
): DetailsSwitch {
  const [popped, setPopped] = useState(false)
  const given = useAside()
  const rows = useSlot("thread.details")
  const next = useHere((here) => here.next === true)
  // An Arc's says at least what it hears, in the new window.
  const drawn =
    of !== null &&
    ((next && of.arc) || hasCard(rows, of.plan, next ? undefined : of.told))
  const aside = placeOf(drawn ? given : null, wide)
  // Popped open, then drawn elsewhere: it does not open by itself once
  // the popover is the card's place again.
  if (popped && (aside || wide)) setPopped(false)
  const some = { rows, drawn }
  if (aside)
    return { ...some, where: "aside", shown: aside.front, show: aside.ask }
  return wide
    ? { ...some, where: "beside", shown: kept, show: keep }
    : { ...some, where: "popover", shown: popped, show: setPopped }
}

export type DetailsSwitch = {
  /** The modules' rows, the Slot `thread.details`, read here alone. */
  rows: readonly Filler<"thread.details">[]
  /** Whether there is a card to draw (`hasCard`, and a Project). */
  drawn: boolean
  /** Where the card is: in the place the Thread took of its frame
   * (`placeOf`), beside the messages, or in a popover. */
  where: "aside" | "beside" | "popover"
  shown: boolean
  show: (shown: boolean) => void
}

/** Whether a Task has a details card to draw: a module's `rows`, but for
 * one that draws nothing for many a Task (`maybe`), a Plan, or what its
 * session read of Banda. */
const hasCard = (
  rows: readonly Filler<"thread.details">[],
  plan: TaskStep[],
  told?: SessionTold
) =>
  rows.some(({ maybe }) => !maybe) ||
  progress(plan) !== null ||
  told !== undefined

/** The card and its button, where the switch says (`at.where`): in the
 * frame's place, at the Thread's top right, or in a popover; `shown` as
 * the Thread says it, the place's or its own. None when the Task has no
 * Plan, no module gives it rows and no session of its read Banda's words
 * yet. */
export function ThreadDetails({
  at: { rows: details, drawn, where, shown, show: onShown },
  scope,
  state,
  arc,
  onGo,
  run,
  ...props
}: Omit<DetailsProps, "copy"> & {
  /** The Task as its engine says it, once it does: its Plan, the Copy it
   * works in, what its session read of Banda as it last opened (ADR 0165)
   * and what it used. */
  state: ThreadState | undefined
  /** The Arc it is of, as the list says it, in the new window: what it
   * hears and spent shows first (#2742, row 67). */
  arc: ListedThread | undefined
  /** How the card runs the window's actions, as the settings that change
   * what its session read. */
  run?: (action: string, args?: { [key: string]: JsonValue }) => void
  /** Goes to the item of the Task's a step last changed at. */
  onGo: (at: string) => void
  /** The card's switch, the Thread's (`useDetailsSwitch`). */
  at: DetailsSwitch
  /** Makes an element the Thread's scope (`useScope`'s ref): the card in
   * the frame's place is outside the Thread's own element, and a key
   * pressed in its rows is the Thread's still. */
  scope: (element: HTMLElement | null) => (() => void) | undefined
}) {
  const next = useHere((here) => here.next === true)
  const layout = useFile(AGENTS_FILE).details
  if (!drawn) return null
  const { plan = [], told, copy, usage } = state ?? {}
  const working = state?.turns.some((turn) => turn.state === "running") ?? false
  const far = progress(plan)
  const steps = far && <TaskPlan steps={plan} working={working} onGo={onGo} />
  const { project } = props
  const section = (id: string, label: string, holds: ReactNode) => (
    <section
      key={id}
      aria-label={label}
      className="flex flex-col gap-0.5 border-t pt-1 first:border-t-0 first:pt-0 empty:hidden [&+section]:mt-1"
    >
      {holds}
    </section>
  )
  const card = next ? (
    <DetailsSections
      sections={[
        // Named for a Task too, so an order made there keeps their place.
        {
          id: "agents.hears",
          label: "Hears",
          holds: arc?.hears && <Hears hears={arc.hears} project={project} />,
        },
        {
          id: "agents.spent",
          label: "Spent",
          holds: arc && usage && <Spent usage={usage} />,
        },
        { id: PLAN, label: "Plan", holds: steps },
        // Its own head names each.
        ...details.map(({ id, Fill }) => ({
          id,
          holds: <Fill {...props} copy={copy} />,
        })),
      ]}
      opening={props.opening}
      run={run}
    />
  ) : (
    <div className="hidden flex-col has-[>section:not(:empty)]:flex">
      {steps && section(PLAN, "Plan", steps)}
      {details.map(({ id, Fill }) =>
        section(id, id, <Fill {...props} copy={copy} />)
      )}
      {told &&
        props.thread &&
        section(
          "agents.told",
          "What its session read",
          <Told
            engine={props.engine}
            project={props.project}
            thread={props.thread}
            told={told}
            run={run}
          />
        )}
    </div>
  )
  // The count, where the card does not show to say it, or not the Plan.
  const planOff = next && layout?.hidden.includes(PLAN) === true
  const count = far && (planOff || where === "popover" || !shown) ? far : null
  const button = (
    <Button
      variant="ghost"
      size={count ? "xs" : "icon-xs"}
      aria-label="Task details"
      aria-pressed={shown}
      title={
        far
          ? `Task details (Ctrl+Shift+B) · Plan ${far.done} of ${far.of}${far.waits ? ", a step waits for you" : ""}`
          : "Task details (Ctrl+Shift+B)"
      }
      className={cn("shrink-0 aria-pressed:bg-muted", count && "px-1.5")}
      onClick={where !== "popover" ? () => onShown(!shown) : undefined}
    >
      <SquareMenuIcon />
      {count && (
        <span
          className={cn(
            "font-normal tabular-nums",
            count.waits && "font-medium text-attention"
          )}
        >
          {count.done}/{count.of}
        </span>
      )}
    </Button>
  )
  // The one card, in the frame's place alone: the frame says whether it
  // is in front.
  if (where === "aside")
    return (
      <>
        <InHeader>{button}</InHeader>
        <InAside>
          <div ref={scope}>{card}</div>
        </InAside>
      </>
    )
  if (where === "beside")
    return (
      <>
        <InHeader>{button}</InHeader>
        {shown && next && (
          <aside
            aria-label="Task details"
            style={{
              width: CARD,
              top: GAP / 2,
              right: GAP,
              // The dock's own room under the composer, `pb-4`.
              maxHeight: `calc(100% - ${GAP / 2 + 16}px)`,
            }}
            className="absolute z-float flex flex-col rounded-card border bg-block not-has-[section:not(:empty),[data-none]]:hidden"
          >
            <ScrollArea
              stop={false}
              className="flex min-h-0 flex-col *:data-[slot=scroll-area-viewport]:min-h-0"
            >
              <div className="p-1">{card}</div>
            </ScrollArea>
          </aside>
        )}
        {shown && !next && (
          <aside
            aria-label="Task details"
            style={{ width: CARD, top: GAP / 2, right: GAP }}
            className="absolute z-10 rounded-card bg-popover/80 p-1.5 shadow-float ring-1 ring-foreground/10 backdrop-blur"
          >
            {card}
          </aside>
        )}
      </>
    )
  return (
    <InHeader>
      <Popover open={shown} onOpenChange={onShown}>
        <PopoverTrigger render={button} />
        <PopoverContent
          aria-label="Task details"
          style={{ width: CARD }}
          className="p-1.5"
        >
          {card}
        </PopoverContent>
      </Popover>
    </InHeader>
  )
}
