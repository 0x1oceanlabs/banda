/**
 * Thread details (ADR 0034, decision 4): the card of rows the modules
 * give, as T3 Code's, Threads' Slot `thread.details`, which it reads here
 * alone. It sits at the Thread's top right when the Thread is wide enough
 * to hold it beside the messages, open until the Person hides it; when
 * narrower, it opens in a popover under its button. The button is in the
 * Thread's header, and Ctrl+Shift+B does the same. The Thread centres its
 * messages in the space left of the card. A module's key may ask
 * the focused Thread's card to show with a part of its rows open
 * (`agents.task.details`).
 *
 * Where the frame gives the Thread a place beside it (`Aside`, the new
 * window's card: a tab of the side panel; #2742, row 44), the same card
 * is drawn there and nowhere else (`placeOf`). It has one state wherever
 * it stands, shown or not, which the Thread's Pane keeps (#5717): its
 * button, its key and the tab's × all change that one, and the tab is
 * there while it is shown.
 *
 * A Task and an Arc have the same card, called Details, in one order
 * (#5769): For you, the Plan (ADR 0163), the work, which is On it and the
 * modules' rows, Goals, Keeping an eye on and, last, what it hears. For
 * you, On it, Goals, Keeping an eye on and Hears are an Arc's alone
 * (`Desk.tsx`). Where the card is not beside the messages, its button
 * says how far a Task's Plan is, "2/5", in the attention's colour while a
 * step waits for the Person, and how much waits for them of an Arc.
 *
 * In the new window each section has a head that folds it
 * (`DetailsSection`; #2742, rows 45, 47 and 48), in the order the Person
 * put them (`sections.tsx`); the card beside the messages looks as the
 * composer does and grows down to its bottom line; and what the session
 * read is not in it.
 */
import { type RefObject, useEffect, useRef, useState } from "react"
import type { JsonValue } from "@banda/contract"
import { AGENTS_FILE, type TaskStep } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import {
  type AsidePlace,
  HEAD_ON,
  InAside,
  InHeader,
  useAside,
  useAsideSwitch,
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
import { useMinute } from "@banda/ui/hooks/use-now"
import { useFile } from "@banda/ui/lib/look"
import { cn } from "@banda/ui/lib/utils"
import { SquareMenuIcon } from "lucide-react"
import type { ForYou } from "@banda/ui/lib/for-you"
import {
  type Desk,
  type DeskOf,
  EyeSection,
  ForYouSection,
  GoalsSection,
  OnItSection,
  useDesk,
} from "./Desk"
import { awayOf } from "./ArcAway"
import { asItWas } from "./arc-words"
import { HearsLine } from "./HearsLine"
import { DetailsSections } from "./sections"
import type { ThreadState } from "./state"
import { TaskPlan } from "./TaskPlan"
import { progress } from "./plan"

/** The Plan's section, by its id, and those of an Arc's desk. */
const PLAN = "agents.plan"
/** What an Arc's Plan is kept folded or open by. */
const ARC_PLAN = "agents.desk.plan"
export const FOR_YOU = "agents.desk.for-you"
const ON_IT = "agents.desk.on-it"
const GOALS = "agents.desk.goals"
const EYE = "agents.desk.eye"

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
 * it, which its button, Ctrl+Shift+B and an App's key all take. The Pane
 * keeps whether it is shown (`kept` and `keep`, its arg `details`),
 * beside the messages and in its frame's place alike. In the place
 * (`placeOf`), it shows while it is kept and the place is in front:
 * shown, the place is asked in front, and hidden, it leaves the place,
 * its tab with it. The frame is told this switch, for the tab's × and
 * what brings it back. With no place and no room beside the messages, it
 * is popped open for a moment.
 */
export function useDetailsSwitch(
  wide: boolean,
  kept: boolean,
  keep: (shown: boolean) => void,
  /** What the frame gave to keep of its place, and the way to keep it:
   * its own to read (`useAsideSwitch`). */
  place: { kept: JsonValue | undefined; keep: (kept: JsonValue) => void },
  /** The Task's Plan, which the card is drawn of with its rows; none where
   * the Thread draws no card, as one in no Project. A Thread with no card
   * takes no place, so no key shows an empty one. */
  plan: TaskStep[] | null,
  /** What an Arc's desk is made of (`useDesk`). */
  arc: DeskOf
): DetailsSwitch {
  const desk = useDesk(arc)
  const gone = desk ? awayOf(arc.shown) : undefined
  const [popped, setPopped] = useState(false)
  const given = useAside()
  const rows = useSlot("thread.details")
  // An Arc has its card from its start: whether it needs its Person and
  // what it hears are said there.
  const drawn = plan !== null && (desk !== null || hasCard(rows, plan))
  const aside = placeOf(drawn ? given : null, wide)
  // Popped open, then drawn elsewhere: it does not open by itself once
  // the popover is the card's place again.
  if (popped && (aside || wide)) setPopped(false)
  const hidden = useFile(AGENTS_FILE).details?.hidden
  // What was asked last: `kept` and the place's `front` come back a
  // moment after a press, and a second press before then would read the
  // old ones.
  const wanted = useRef(kept)
  useEffect(() => {
    wanted.current = kept
  }, [kept])
  const front = aside?.front ?? false
  const inFront = useRef(front)
  useEffect(() => {
    inFront.current = front
  }, [front])
  // Kept shown or hidden, and in the frame's place brought in front or
  // put back with it: the tab's × and what brings it back (the frame's,
  // `useAsideSwitch`).
  const put = (shown: boolean) => {
    if (shown !== wanted.current) {
      wanted.current = shown
      keep(shown)
    }
    inFront.current = (aside?.ask(shown) ?? false) && shown
  }
  // None while there is no card to draw: nothing would come of it.
  useAsideSwitch(drawn ? kept : undefined, put, place.kept, place.keep)
  // Its button and its key: in the place, what is not in front is not
  // theirs to hide, as a card that draws no row and so came to no front.
  const show = (shown: boolean) => {
    if (aside && !shown && !inFront.current) return
    put(shown)
  }
  const at = aside
    ? {
        where: "aside" as const,
        shown: kept && aside.front,
        show,
      }
    : wide
      ? { where: "beside" as const, shown: kept, show }
      : {
          where: "popover" as const,
          shown: popped,
          show: setPopped,
        }
  const sees = (id: string) =>
    drawn && at.shown && at.where !== "popover" && !hidden?.includes(id)
  const panel = aside?.panel ?? false
  return { rows, drawn, desk, gone, kept, panel, ...at, sees }
}

export type DetailsSwitch = {
  /** The modules' rows, the Slot `thread.details`, read here alone. */
  rows: readonly Filler<"thread.details">[]
  /** Whether there is a card to draw, in a Project: a Task's by
   * `hasCard`; an Arc's always. */
  drawn: boolean
  /** An Arc's desk, which its card begins with; none for a Task. */
  desk: Desk | null
  /** An Arc's machine is away, `since` when, where the window knows: its
   * details are what was last heard. */
  gone: ReturnType<typeof awayOf>
  /** Where the card is: in the place the Thread took of its frame
   * (`placeOf`), beside the messages, or in a popover. */
  where: "aside" | "beside" | "popover"
  /** The frame's place is on screen, as a side panel open: the card is a
   * tab there, and the head has no button for it (#5716). */
  panel: boolean
  /** Whether its Person keeps it shown: its one state wherever it
   * stands. In the frame's place it is drawn only while so. */
  kept: boolean
  shown: boolean
  show: (shown: boolean) => void
  /** Whether the section `id` is in sight now: the card shows where it
   * stays, and its Person did not hide the section. What a section says
   * in a number is said elsewhere while it is not. */
  sees: (id: string) => boolean
}

/** A module may provide a row only for some Tasks. */
const hasCard = (rows: readonly Filler<"thread.details">[], plan: TaskStep[]) =>
  rows.some(({ maybe }) => !maybe) || progress(plan) !== null

/** The card and its button, where the switch says (`at.where`): in the
 * frame's place, at the Thread's top right, or in a popover; `shown` as
 * the Thread says it, the place's or its own. None where the switch says
 * there is no card to draw (`drawn`). */
export function ThreadDetails({
  at: {
    rows: details,
    drawn,
    desk,
    gone,
    where,
    panel,
    kept,
    shown,
    show: onShown,
    sees,
  },
  scope,
  state,
  onGo,
  run,
  ...props
}: Omit<DetailsProps, "copy"> & {
  /** The Task as its engine says it, once it does: its Plan, the Copy it
   * works in, and what its session read of Banda as it last opened (ADR
   * 0165). */
  state: ThreadState | undefined
  /** How the card runs the window's actions, as the settings that change
   * what its session read. */
  run?: (action: string, args?: { [key: string]: JsonValue }) => void
  /** Goes to the item of the Task's a step last changed at, or to where
   * a thing on an Arc's desk is. */
  onGo: (at: string | ForYou) => void
  /** The card's switch, the Thread's (`useDetailsSwitch`). */
  at: DetailsSwitch
  /** Makes an element the Thread's scope (`useScope`'s ref): the card in
   * the frame's place is outside the Thread's own element, and a key
   * pressed in its rows is the Thread's still. */
  scope: (element: HTMLElement | null) => (() => void) | undefined
}) {
  if (!drawn) return null
  const { plan = [], copy } = state ?? {}
  const working = state?.turns.some((turn) => turn.state === "running") ?? false
  const far = progress(plan)
  const steps = far && (
    <TaskPlan
      steps={plan}
      working={working}
      onGo={onGo}
      brief={desk !== null}
    />
  )
  const called = "Details"
  const sections = (
    <DetailsSections
      sections={[
        // An Arc's own stand only in an Arc's, so the order a Person makes
        // in a Task names none of them.
        desk && {
          id: FOR_YOU,
          label: "For you",
          holds: <ForYouSection list={desk.forYou} onGo={onGo} />,
        },
        {
          id: PLAN,
          label: "Plan",
          holds: steps,
          ...(desk && { folded: true, fold: ARC_PLAN }),
        },
        desk && {
          id: ON_IT,
          label: "On it",
          // With none at work it still leads to all it leads.
          holds: desk.leads > 0 && (
            <OnItSection
              tasks={desk.onIt}
              leads={desk.leads}
              onAll={desk.openLed}
              onOpen={desk.open}
            />
          ),
        },
        // Its own head names each.
        ...details.map(({ id, Fill }) => ({
          id,
          holds: <Fill {...props} copy={copy} arc={desk !== null} />,
        })),
        desk && {
          id: GOALS,
          label: "Goals",
          holds: desk.goals.length > 0 && (
            <GoalsSection goals={desk.goals} onOpen={desk.openGoal} />
          ),
        },
        desk && {
          id: EYE,
          label: "Keeping an eye on",
          folded: true,
          holds: desk.eye.length > 0 && (
            <EyeSection
              waits={desk.eye}
              away={gone !== undefined}
              onStop={desk.stop}
              now={desk.eyeNow}
            />
          ),
        },
      ].filter((one) => one !== null)}
      opening={props.opening}
      run={run}
    />
  )
  const card = desk ? (
    <div data-desk="" className="flex flex-col gap-3">
      {gone && <AsItWas since={gone.since} />}
      <div className={gone && "text-muted-foreground [&_li_svg]:opacity-60"}>
        {sections}
      </div>
      <HearsLine
        // What was asked for one Arc is not another's.
        key={desk.arc.id}
        arc={desk.arc}
        project={props.project}
        away={gone !== undefined}
        hear={desk.hear}
      />
    </div>
  ) : (
    sections
  )
  // The count, where the card does not show to say it, or not its
  // section: how far a Task's Plan is; of an Arc, how much waits for its
  // Person, the desk's one count.
  const count = !desk && far && !sees(PLAN) ? far : null
  const mine = desk && !sees(FOR_YOU) ? desk.forYou.length : 0
  const button = (
    <Button
      variant="ghost"
      size={count || mine ? "sm" : "icon-sm"}
      aria-label={called}
      aria-pressed={shown}
      title={
        desk
          ? `Details (Ctrl+Shift+B) · ${desk.forYou.length || "Nothing"} for you`
          : far
            ? `Details (Ctrl+Shift+B) · Plan ${far.done} of ${far.of}${far.waits ? ", a step waits for you" : ""}`
            : "Details (Ctrl+Shift+B)"
      }
      className={cn(
        "shrink-0 [&_svg]:size-4",
        HEAD_ON,
        (count || mine > 0) && "px-1.5"
      )}
      // The focus stays where it was, as in the message: left on the button
      // by a click, the next key, Shift alone too, drew its ring (#5779).
      onMouseDown={
        where !== "popover" ? (event) => event.preventDefault() : undefined
      }
      onClick={where !== "popover" ? () => onShown(!shown) : undefined}
    >
      <SquareMenuIcon />
      {mine > 0 && (
        <span
          data-for-you=""
          className="font-medium text-attention tabular-nums"
        >
          {mine}
        </span>
      )}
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
  // The one card, in the frame's place alone, while it is kept shown:
  // the frame says whether it is in front.
  // Beside the side panel the head has no button for it: the details
  // are a tab there, and + brings a closed one back (#5716). With the
  // panel not on screen the button opens it.
  if (where === "aside")
    return (
      <>
        {!panel && <InHeader>{button}</InHeader>}
        {kept && (
          <InAside>
            <div ref={scope}>{card}</div>
          </InAside>
        )}
      </>
    )
  if (where === "beside")
    return (
      <>
        <InHeader>{button}</InHeader>
        {shown && (
          <aside
            aria-label={called}
            style={{
              width: CARD,
              top: GAP / 2,
              right: GAP,
              // The dock's own room under the composer, `pb-4`.
              maxHeight: `calc(100% - ${GAP / 2 + 16}px)`,
            }}
            // Plain on the card, a Task's as an Arc's: no edge and
            // no ground of its own (the reference; #5717).
            className="absolute z-float flex flex-col not-has-[section:not(:empty),[data-none]]:hidden"
          >
            <ScrollArea
              stop={false}
              className="flex min-h-0 flex-col *:data-[slot=scroll-area-viewport]:min-h-0"
            >
              <div className="p-1">{card}</div>
            </ScrollArea>
          </aside>
        )}
      </>
    )
  return (
    <InHeader>
      <Popover open={shown} onOpenChange={onShown}>
        <PopoverTrigger render={button} />
        <PopoverContent
          aria-label={called}
          style={{ width: CARD }}
          className="p-1.5"
        >
          {card}
        </PopoverContent>
      </Popover>
    </InHeader>
  )
}

/** Over an Arc's details while its machine is away: as of when they are. */
function AsItWas({ since }: { since: number | undefined }) {
  const now = useMinute()
  return (
    <p className="px-2 pt-2 text-meta text-muted-foreground">
      {asItWas(since, now)}
    </p>
  )
}
