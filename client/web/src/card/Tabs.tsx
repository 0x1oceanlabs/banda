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
 * Before them, pinned, the Task details' tab (row 44): the Thread's own
 * card, which it draws in the panel (the kit's `Aside`). It has no ×,
 * and is there only while the Thread has something to say in it.
 *
 * A panel split in two has a row for each tile (rows 39 and 40), and a tab
 * is carried along its row, to the other, or below to split the panel
 * (`carry.ts`): the others slide apart for it.
 */
import { BandaMark, MARK_WORDS } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { type AsidePlace, CARD_HEAD } from "@banda/ui/components/pane-header"
import { watchWidth } from "@banda/ui/hooks/use-wider-than"
import { cn } from "@banda/ui/lib/utils"
import type { Chime } from "@banda/ui/sound"
import { SquareMenuIcon, XIcon } from "lucide-react"
import type { PointerEvent } from "react"
import { nameOf, useSaid } from "../registry"
import { useKeptNames } from "../tiling/kept"
import type { Entry } from "../tiling/model"
import { AgentMark, type Frame } from "../tiling/PaneFrame"
import { type Carry, slidesOf } from "./carry"

/** A tab's shell, and its button's: a Pane's and the pinned one's. At its
 * least it holds its icon, some letters and its ×. */
const TAB =
  "h-7 min-w-24 items-center rounded-control text-muted-foreground hover:text-foreground data-[shown=true]:bg-muted/60 data-[shown=true]:text-foreground tabs-focused:data-[shown=true]:bg-muted"
const TAB_BUTTON =
  "flex h-full min-w-0 grow items-center gap-1.5 pr-1 pl-2 outline-none last:pr-2 focus-visible:underline"

/** The tab in front's ref: its row scrolls it into sight as it comes there. */
const inSight = (tab: Element | null) =>
  tab?.scrollIntoView({ block: "nearest", inline: "nearest" })

/** The ref of what moves the tabs as it is resized, their row and the
 * details' tab before them: the one in front stays in sight. */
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
}: {
  entries: readonly Entry[]
  /** Which of `entries` is in front; none while the details are. */
  active: number
  /** The Task details' place in the panel: whether it is in front, and
   * the way to ask for it or to put it back. None where the panel has no
   * such place. */
  details: AsidePlace | null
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
}) {
  const said = useSaid()
  const names = useKeptNames()
  const { by, cell } = carry ? slidesOf(carry, tile) : {}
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
        CARD_HEAD
      )}
    >
      {details && (
        <div
          ref={details.front ? comesInSight : keepsInSight}
          role="presentation"
          data-shown={details.front}
          // Only while the Thread drew a row in its place, which the card
          // says in a variable (`--details-tab`): a rule that styled the
          // tab by what the card has would work the page's style out
          // again at every row a Thread gains (#2448).
          className={cn(TAB, "[display:var(--details-tab,none)]")}
        >
          <button
            type="button"
            role="tab"
            aria-selected={details.front}
            data-details-tab=""
            title="Task details"
            className={TAB_BUTTON}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => details.ask(true)}
          >
            <SquareMenuIcon className="size-3.5 shrink-0" />
            <span className="min-w-0 truncate">Task details</span>
          </button>
        </div>
      )}
      {cell && (
        <span
          aria-hidden
          data-cell=""
          className="pointer-events-none absolute left-0 h-7 rounded-control border-2 border-foreground/20 bg-muted/40"
          style={{ width: cell.width, translate: `${cell.left}px 0` }}
        />
      )}
      {entries.map((entry, e) => {
        const { title, Icon } = nameOf(
          entry.pane,
          said.get(entry.id),
          names.get(entry.id)
        )
        const call = called(entry)
        const shown = e === active
        const closes = entry.id !== lead
        // A Thread has a place of its own, the first tab or the last.
        const carries = onLift && entry.id !== lead && entry.id !== beside
        const slides = by?.get(entry.id)
        // The hand's close, the action the key runs: it asks first
        // where the Pane says what closing it ends (`closing.ts`).
        const close = () =>
          entry.id === beside
            ? frame.run("pane.unbeside", { thread: entry.id })
            : frame.run("pane.close", { entry: entry.id })
        return (
          <div
            key={entry.id}
            ref={shown ? inSight : undefined}
            role="presentation"
            data-shown={shown}
            data-carries={carries ? entry.id : undefined}
            data-last={entry.id === beside ? entry.id : undefined}
            className={cn(
              "flex group-data-carrying/tabs:transition-[translate] group-data-carrying/tabs:duration-(--dur) group-data-carrying/tabs:ease-(--ease) in-data-still:transition-none motion-reduce:transition-none",
              TAB,
              // The copy under the pointer stands for it.
              carry?.entry === entry.id && "opacity-0"
            )}
            style={slides ? { translate: `${slides}px 0` } : undefined}
          >
            <button
              type="button"
              role="tab"
              aria-selected={shown}
              data-pane={entry.id}
              title={call ? `${title} · ${MARK_WORDS[call]}` : title}
              className={TAB_BUTTON}
              // The focus stays in the tile, as a Deck's names take none.
              onMouseDown={(event) => event.preventDefault()}
              // Linux pastes on mouseup. Closing the tab would paste
              // the selection into the composer that takes focus.
              onMouseUp={(event) => {
                if (event.button === 1 && closes) event.preventDefault()
              }}
              onPointerDown={
                carries ? (event) => onLift(event, entry.id) : undefined
              }
              // Its Pane in front: the focus gone there puts the details
              // back, as the card says.
              onClick={() => void frame.focus(entry.id)}
              onAuxClick={(event) => {
                if (event.button === 1 && closes) close()
              }}
            >
              {call ? (
                <BandaMark
                  variant="agent"
                  state={call}
                  playful={0}
                  className="size-3.5 shrink-0"
                />
              ) : (
                Icon && <Icon className="size-3.5 shrink-0" />
              )}
              <span className="min-w-0 truncate">{title}</span>
              {marked(entry) && <AgentMark />}
            </button>
            {closes && (
              <Button
                variant="ghost"
                size="icon-row"
                tabIndex={-1}
                aria-label={
                  entry.id === beside
                    ? `Take ${title} out of the card`
                    : `Close ${title}`
                }
                title={entry.id === beside ? "Take out of the card" : "Close"}
                className="mr-1 shrink-0 text-muted-foreground"
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => close()}
              >
                <XIcon />
              </Button>
            )}
          </div>
        )
      })}
    </div>
  )
}
