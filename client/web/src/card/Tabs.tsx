/**
 * The tabs of the card's side panel (#2742, rows 37 and 38; ADR 0188):
 * one for each Pane beside the Agent, its icon and its name, the one in
 * front filled, fuller while its Pane has the focus, each with its ×. A
 * click shows the Pane, which is the frame's focus; × and a middle click
 * close it, as the key does, but the Group's Thread where it is a tab:
 * a Task has no close. A tab whose Thread calls the Person carries its
 * mark in its icon's place, so no call hides behind another tab, and one
 * an Agent opened its dot. Tabs get narrower together down to a few
 * letters of their names; more than the row holds so scroll in it, the
 * one in front always in sight.
 *
 * Among them the Task details' tab (row 44; #5717): the Thread's own
 * card, which it draws in the panel (the kit's `Aside`). It is a tab as
 * any other: it has its ×, is carried along its row, and comes back by
 * the key that brings a Pane back; it is there while the Thread shows
 * its details and has something to say in them (`details.ts`).
 *
 * A panel split in two has a row for each tile (rows 39 and 40), and a tab
 * is carried along its row, to the other, or below to split the panel
 * (`carry.ts`): the others slide apart for it.
 */
import { BandaMark, MARK_WORDS } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { CARD_HEAD } from "@banda/ui/components/pane-header"
import { watchWidth } from "@banda/ui/hooks/use-wider-than"
import { cn } from "@banda/ui/lib/utils"
import type { Chime } from "@banda/ui/sound"
import { AppWindowIcon, SquareMenuIcon, XIcon } from "lucide-react"
import type { PointerEvent, ReactNode, Ref } from "react"
import { nameOf, useSaid } from "../registry"
import { useKeptNames } from "../tiling/kept"
import type { Entry } from "../tiling/model"
import { AgentMark, type Frame } from "../tiling/PaneFrame"
import { type Carry, slidesOf } from "./carry"
import { DETAILS_TAB, type DetailsTab } from "./details"

/** A tab's shell, and its button's: a Pane's and the details'. Its sign,
 * then its name, which never moves: its × stands in the sign's place,
 * under the pointer and under the keys' focus, and on a touch screen in
 * the tab in front (#5717). It is as wide as its name, to a most, and
 * the row scrolls before a name is cut. Carried, the others slide apart
 * for it. */
const TAB =
  "group/tab relative flex h-8 max-w-50 shrink-0 items-center rounded-control text-muted-foreground hover:text-foreground data-[shown=true]:bg-muted/60 data-[shown=true]:text-foreground tabs-focused:data-[shown=true]:bg-muted"
const SLIDES =
  "group-data-carrying/tabs:transition-[translate] group-data-carrying/tabs:duration-(--dur) group-data-carrying/tabs:ease-(--ease) in-data-still:transition-none motion-reduce:transition-none"
const TAB_BUTTON =
  "peer/name group/name flex h-full min-w-0 grow items-center gap-2 pr-3 pl-2 outline-none focus-visible:underline"
/** A tab's sign, and what shows its × in the sign's place. */
const SIGN =
  "grid size-4 shrink-0 place-items-center transition-opacity duration-(--dur-fast) ease-(--ease)"
// Under a finger nothing hovers: there the × takes a press only in the
// tab in front, which shows it, and a tap on another tab's sign is the
// tab's.
const CLOSES =
  "opacity-0 group-hover/tab:opacity-100 peer-focus-visible/name:opacity-100 pointer-coarse:pointer-events-none pointer-coarse:group-data-[shown=true]/tab:pointer-events-auto pointer-coarse:group-data-[shown=true]/tab:opacity-100"
const GIVES_WAY =
  "group-hover/tab:opacity-0 group-focus-visible/name:opacity-0 pointer-coarse:group-data-[shown=true]/tab:opacity-0"

/** A narrow card's row is its one head (#5716): the tab in front takes the
 * room there is, its name cut only past it, and the row scrolls before no
 * name is left; any other is its sign alone, its name for a screen reader and under the pointer. */
const IN_FRONT = "max-w-none min-w-24 shrink has-[input]:min-w-40"
const ALONE = "[&_[data-tab-name]]:sr-only [&>button]:px-2"

/** The tab in front's ref: its row scrolls it into sight as it comes there. */
const inSight = (tab: Element | null) =>
  tab?.scrollIntoView({ block: "nearest", inline: "nearest" })

/** The ref of what moves the tabs as it is resized, their row and the
 * details' tab among them: the one in front stays in sight. */
const keepsInSight = (element: HTMLElement | null) => {
  if (!element) return
  const row = element.closest("[data-tabs]")
  return watchWidth(element, () =>
    inSight(row?.querySelector("[data-shown=true]") ?? null)
  )
}

/** The details' tab's ref while they are in front: they come there by a key
 * too, which changes no width. */
const comesInSight = (element: HTMLElement | null) => {
  inSight(element)
  return keepsInSight(element)
}

export function CardTabs({
  entries,
  active,
  details,
  focused,
  lead,
  beside,
  called,
  marked,
  frame,
  tile = 0,
  carry,
  onLift,
  signs = false,
  leadTab,
}: {
  entries: readonly Entry[]
  /** Which of `entries` is in front; none while the details are. */
  active: number
  /** The Task details' tab among these; none where the row has none. */
  details: DetailsTab | null
  /** The Pane in front has the focus: the card's one sign of where it
   * is, as it draws no ring. */
  focused: boolean
  /** The Group's Thread, by its id, where it is a tab. */
  lead: string | undefined
  /** The Thread put beside the Group's, by its id: its × takes it out of
   * the card and leaves its Task as it was (row 96). */
  beside: string | undefined
  called: (entry: Entry) => Chime | undefined
  /** An Agent opened it, and the Person has not looked at it yet. */
  marked: (entry: Entry) => boolean
  frame: Frame
  /** Which of the panel's tiles the row is over, the upper 0. */
  tile?: number
  /** The tab carried now, over any row. */
  carry?: Carry
  /** A tab pressed, which a move carries; none where none is. */
  onLift?: (event: PointerEvent<HTMLElement>, entry: string) => void
  /** A tab that is not in front is its sign alone. */
  signs?: boolean
  /** The lead's tab as the card's head: its own sign, how its Task stands,
   * and what draws its button, or the title's field in its place. */
  leadTab?: { sign: ReactNode; draw: (button: ReactNode) => ReactNode }
}) {
  const said = useSaid()
  const names = useKeptNames()
  const { by, cell } = carry ? slidesOf(carry, tile) : {}
  // A tab's shell while one is carried: the copy under the pointer stands
  // for the one lifted, and the others slide.
  const shell = (id: string, narrow: string | false) => ({
    className: cn(SLIDES, TAB, narrow, carry?.entry === id && "opacity-0"),
    style: by?.get(id) ? { translate: `${by.get(id)}px 0` } : undefined,
  })
  // A tab as the row draws it, a Pane's or the details': one shape, and
  // one set of rules for the mouse.
  const tab = (drawn: {
    id: string
    shown: boolean
    ref: Ref<HTMLDivElement> | undefined
    /** How it is carried, and what else names it for the card. */
    names: Record<`data-${string}`, string | undefined>
    button: Record<`data-${string}`, string>
    title: string
    tip: string
    icon: ReactNode
    /** After its name, as an Agent's mark. */
    mark?: ReactNode
    /** Draws its button, where the row is the card's head. */
    draw?: (button: ReactNode) => ReactNode
    onClick: () => void
    lift: ((event: PointerEvent<HTMLElement>) => void) | undefined
    close: (() => void) | undefined
    closes: [label: string, tip: string]
  }) => {
    // A sign alone has no ×: a finger's tap on it shows its Pane.
    const crossed = drawn.close && (!signs || drawn.shown)
    const button = (
      <button
        type="button"
        role="tab"
        aria-selected={drawn.shown}
        {...drawn.button}
        title={drawn.tip}
        className={TAB_BUTTON}
        // The focus stays in the tile, as a Deck's names take none.
        onMouseDown={(event) => event.preventDefault()}
        // Linux pastes on mouseup. Closing the tab would paste
        // the selection into the composer that takes focus.
        onMouseUp={(event) => {
          if (event.button === 1 && drawn.close) event.preventDefault()
        }}
        onPointerDown={drawn.lift}
        onClick={drawn.onClick}
        onAuxClick={(event) => {
          if (event.button === 1) drawn.close?.()
        }}
      >
        <span className={cn(SIGN, crossed && GIVES_WAY)}>{drawn.icon}</span>
        <span data-tab-name="" className="min-w-0 truncate">
          {drawn.title}
        </span>
        {drawn.mark}
      </button>
    )
    return (
      <div
        key={drawn.id}
        ref={drawn.ref}
        role="presentation"
        data-shown={drawn.shown}
        {...drawn.names}
        {...shell(drawn.id, signs && (drawn.shown ? IN_FRONT : ALONE))}
      >
        {drawn.draw ? drawn.draw(button) : button}
        {crossed && (
          <Button
            variant="ghost"
            size="icon-row"
            tabIndex={-1}
            aria-label={drawn.closes[0]}
            title={drawn.closes[1]}
            className={cn(
              "absolute left-1.5 text-muted-foreground transition-opacity duration-(--dur-fast) ease-(--ease)",
              CLOSES
            )}
            onMouseDown={(event) => event.preventDefault()}
            onClick={drawn.close}
          >
            <XIcon />
          </Button>
        )}
      </div>
    )
  }
  const tabs = entries.map((entry, e) => {
    const { title, Icon } = nameOf(
      entry.pane,
      said.get(entry.id),
      names.get(entry.id)
    )
    const call = called(entry)
    const shown = e === active
    // A Thread has a place of its own, the first tab or the last.
    const carries = onLift && entry.id !== lead && entry.id !== beside
    return tab({
      id: entry.id,
      shown,
      ref: shown ? inSight : undefined,
      names: {
        "data-carries": carries ? entry.id : undefined,
        "data-last": entry.id === beside ? entry.id : undefined,
      },
      button: { "data-pane": entry.id },
      title,
      tip: call ? `${title} · ${MARK_WORDS[call]}` : title,
      icon:
        entry.id === lead && leadTab ? (
          leadTab.sign
        ) : call ? (
          <BandaMark
            variant="agent"
            state={call}
            playful={0}
            className="size-4"
          />
        ) : // A sign alone is never nothing: a Pane this window has no kind
        // for has a Pane's.
        Icon ? (
          <Icon className="size-4" />
        ) : (
          signs && <AppWindowIcon className="size-4" />
        ),
      // Its Pane in front: the focus gone there puts the details
      // back, as the card says; so does the tab of the Pane the
      // focus is in already, as the Thread's own in a narrow card.
      onClick: () => {
        if (details?.front) details.ask(false)
        void frame.focus(entry.id)
      },
      lift: carries ? (event) => onLift(event, entry.id) : undefined,
      // The hand's close, the action the key runs: it asks first
      // where the Pane says what closing it ends (`closing.ts`).
      close:
        entry.id === lead
          ? undefined
          : () =>
              entry.id === beside
                ? frame.run("pane.unbeside", { thread: entry.id })
                : frame.run("pane.close", { entry: entry.id }),
      closes:
        entry.id === beside
          ? [`Take ${title} out of the card`, "Take out of the card"]
          : [`Close ${title}`, "Close"],
      mark: marked(entry) && <AgentMark />,
      draw: entry.id === lead ? leadTab?.draw : undefined,
    })
  })
  // The details' tab among the Panes' own.
  if (details) {
    const lifts = details.close && onLift
    tabs.splice(
      details.at,
      0,
      tab({
        id: DETAILS_TAB,
        shown: details.front,
        ref: details.front ? comesInSight : keepsInSight,
        // Carried as a Pane's tab is, by a name of its own.
        names: { "data-details": lifts ? DETAILS_TAB : undefined },
        button: { "data-details-tab": "" },
        title: "Task details",
        tip: "Task details",
        icon: <SquareMenuIcon className="size-4" />,
        onClick: () => details.ask(true),
        lift: lifts ? (event) => lifts(event, DETAILS_TAB) : undefined,
        close: details.close,
        closes: ["Close Task details", "Close"],
      })
    )
  }
  return (
    <div
      ref={keepsInSight}
      role="tablist"
      data-tabs={tile}
      data-focused={focused}
      data-over={cell && ""}
      data-carrying={carry && ""}
      className={cn(
        "group/tabs relative flex min-w-0 items-center gap-1 overflow-x-auto rounded-control px-2 text-ui transition-colors duration-(--dur-fast) ease-(--ease) [scrollbar-width:none] data-over:bg-foreground/5",
        signs && "pr-1",
        CARD_HEAD
      )}
    >
      {cell && (
        <span
          aria-hidden
          data-cell=""
          className="pointer-events-none absolute left-0 h-7 rounded-control border-2 border-foreground/20 bg-muted/40"
          style={{ width: cell.width, translate: `${cell.left}px 0` }}
        />
      )}
      {tabs}
    </div>
  )
}
