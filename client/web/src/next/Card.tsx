/**
 * The new window's one card, beside the sidebar (#2742, rows 35 and 37):
 * the Group the focus is in, its Thread, the Agent's column, at the left
 * and its other Panes tabs at the right, one in front; a Pane in no Group
 * alone across it. What it shows the engine arranged (`cardOf`); it
 * draws with the tile whoever draws a Pane uses (`PaneFrame`), so a
 * Thread and its composer are the agents App's, found by the registry.
 * It keeps nothing: a tab's click is the frame's focus, as a Deck's.
 *
 * Every Pane of every workspace stays drawn, hidden but the ones the
 * card shows, as the Strips keep theirs: going from a Task to another
 * and back builds no Pane anew.
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { Machine } from "@banda/core"
import { HostsContext, useRun, useSelected, useStore } from "@banda/core/react"
import { BandaMark } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@banda/ui/components/empty"
import { Aside, type AsidePlace } from "@banda/ui/components/pane-header"
import { SURFACE } from "@banda/ui/components/surface"
import { useHoldsMod, useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { cn } from "@banda/ui/lib/utils"
import { noArcYet } from "@banda/ui/status"
import {
  type CSSProperties,
  memo,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import { useItems } from "../calls/stores"
import { draftOf, identityOf, leads, showsOf, unsentIn } from "../registry"
import {
  AGENT_LEAST,
  besideIn,
  cardOf,
  closedIn,
  PANEL_LEAST,
  shownFrom,
  sized,
  tabMoved,
  tiled,
} from "../tiling/card"
import { useTiled } from "../tiling/kept"
import {
  entries,
  type Entry,
  type Width,
  type Workspaces,
} from "../tiling/model"
import { type Frame, PaneFrame } from "../tiling/PaneFrame"
import { type Shows, useShows } from "../tiling/shows"
import { cardFollowed, drawnCard } from "../tiling/tiles"
import type { Closing } from "../window/closing"
import { useNarrow } from "../window/narrow"
import { useCarry } from "../card/carry"
import { Asks } from "../window/Asks"
import { Back } from "./Back"
import { type Before, nextBefore } from "./before"
import { AGENT_WIDTH, Border, rowsOf, SPLIT_ROWS, widthOf } from "./Border"
import { Opens } from "../card/Opens"
import { Doors, Side, Whole } from "./Panel"
import { CardTabs } from "../card/Tabs"

/** The least room two sides need: the two leasts, and the card's own
 * padding and borders, 1.5 rem at the most. */
const TWO_SIDES = AGENT_LEAST + PANEL_LEAST + 1.5
/** A share of the card as the Agent's column is drawn at it. */
const drawAt = (share: number) => widthOf(share, AGENT_LEAST, PANEL_LEAST)

const asIs = (workspaces: Workspaces) => workspaces

/** Whether this machine's engine has said its No Project. */
const answered = (machines: readonly Machine[]) =>
  machines.some((one) => one.host === undefined && one.machine !== undefined)

/** A side whole is what this device looks at (`View.whole`): a button
 * gives its side the focus, then asks what Mod+F asks with the focus
 * there, the side in focus whole or back (`column.maximize`, as the new
 * window runs it). */
async function fill(frame: Frame, entry: string | undefined) {
  if (entry) await frame.focus(entry)
  frame.run("column.maximize")
}

/**
 * Whether the Task details are in front in the side panel (row 44): while
 * they are asked for and the focus is in the Agent beside the panel, else
 * the Pane in front. Derived, so the focus gone to a Pane shows that
 * Pane, and nothing watches it.
 */
export const detailsFront = (
  asked: boolean,
  beside: boolean,
  inAgent: boolean
): boolean => asked && beside && inAgent

/** A Group's lead that shows no Task, is no draft, and keeps no words
 * its Person did not send: a New Task not started. */
const unstarted = (entry: Entry) =>
  leads(entry) &&
  showsOf(entry.pane) === null &&
  draftOf(entry.pane) === null &&
  !unsentIn(entry.pane)

export const Card = memo(function Card({
  modules,
  projectOf,
  shows,
  marked,
  away,
  frame,
  closing,
  covered,
  inset,
  zoomed,
  overview,
  first: moved,
}: {
  modules: readonly string[]
  projectOf: (project: ProjectId) => ProjectSummary | undefined
  /** The Tiling's port: whether a Pane shows an Item, and how it calls. */
  shows: Shows
  /** An Agent opened it, and the Person has not looked at it yet. */
  marked: (entry: Entry) => boolean
  /** The Panes in windows of their own. */
  away: ReadonlySet<string>
  frame: Frame
  /** The question before a hand's close, this Window's. */
  closing: Closing
  /** The drawer or the overview is over it: it takes no key and no
   * click, and no tile of its has the focus. `across`, the list stands in
   * its place in a narrow window, and it is not drawn either: the desk
   * under the list is thinned on glass. */
  covered: boolean | "across"
  /** How wide the sidebar beside it is, in rem; 0 with none. */
  inset: number
  /** The Pane over the whole window, the card's room alone (row 97). */
  zoomed?: string
  /** The overview lies over it (row 99), drawn after the pages' layer
   * (`window/Overviews.tsx`, #4418): its Panes are not drawn. */
  overview?: boolean
  /** On the first run, with no Project yet, not even No Project's:
   * whether the very first start's arrangement moved over (#4031), so no
   * New Task of its comes after the first Arc's draft. On any other run,
   * none. */
  first?: boolean
}) {
  const workspaces = useTiled(asIs)
  // Every Pane there is: each stays drawn, and an App lists what it shows.
  const all = useMemo(
    () => ({ columns: workspaces.list.flatMap((one) => one.columns) }),
    [workspaces]
  )
  const every = useMemo(() => entries(workspaces), [workspaces])
  const { item, called } = useShows(shows, all)
  // With no room for two sides, every Pane is a tab, the Thread first.
  const one = useNarrow(TWO_SIDES, inset)
  const shown = useMemo(() => {
    const at = besideIn(workspaces, leads)
    return cardOf(at.workspace, leads, one, at)
  }, [workspaces, one])
  // A first run shows the first Arc's draft, once (#3892): once this
  // machine's engine has said where its No Project is, which the draft
  // starts in. Nothing is sent on a first run, so a Group's lead that
  // shows no Task and is no draft is the very first start's New Task: one
  // that came in before this window drew gives way to the draft (#4031).
  const run = useRun()
  const first = moved !== undefined
  const offered = useRef(false)
  const none = useItems(noArcYet)
  const here = useStore(useContext(HostsContext).machines, answered)
  const starts = useMemo(() => every.filter(unstarted), [every])
  const drafted = every.some((entry) => draftOf(entry.pane) === "arc")
  const [drew, setDrew] = useState(false)
  if (first && drafted && !drew) setDrew(true)
  // Until the draft is drawn, what gives way to it takes no keys, from
  // before the arrangement moved over: they go to the draft, and a part
  // the Person opened meanwhile, as Settings, keeps them (#4708).
  const giving =
    first &&
    none &&
    !drew &&
    (shown === undefined || starts.length === every.length)
  const empty = giving && moved && here
  const keys = !covered && !giving
  // Those it gives way to go once the draft is there, not before.
  const replaced = useRef<readonly string[]>([])
  useEffect(() => {
    if (!empty || offered.current) return
    offered.current = true
    replaced.current = starts.map((entry) => entry.id)
    run("new.arc@1")
  }, [empty, run, starts])
  useEffect(() => {
    if (!drafted || replaced.current.length === 0) return
    const going = new Set(replaced.current)
    replaced.current = []
    for (const { id } of starts)
      if (going.has(id)) frame.run("pane.close", { entry: id })
  }, [drafted, starts, frame])
  // The card's Panes stand on no workspace the Person sees: no Pane menu
  // of the Tiling's moves, and no header's double click (`Frame.stand`).
  // A hand's close asks first where the Pane says what closing it ends
  // (`closing.ts`, row 56): a head's × is the action the key runs, as
  // a tab's is.
  const own = useMemo<Frame>(
    () => ({
      ...frame,
      stand: undefined,
      closeByHand: (entry) => frame.run("pane.close", { entry }),
    }),
    [frame]
  )
  // Each Pane's doors (rows 97 and 98), made again only as the Panes,
  // the zoom or the Panes away change, so a tile's memo holds.
  const ids = every.map((entry) => entry.id).join(" ")
  const doors = useMemo(
    () =>
      new Map(
        ids
          .split(" ")
          .map((id) => [
            id,
            away.has(id) ? undefined : (
              <Doors entry={id} zoomed={id === zoomed} frame={own} />
            ),
          ])
      ),
    [ids, zoomed, away, own]
  )
  const asked = useSelected(closing.subscribe, closing.get)
  // Each tile is told whether it shows, as the Strip tells its own (ADR
  // 0088, decision 4): a Pane behind another tab draws nothing.
  const card = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    // The list across it or the overview over it hides its Panes, and
    // their pages with them (#4402).
    if (card.current) drawnCard(card.current, covered !== "across" && !overview)
  })
  const {
    thread,
    lead,
    panes = [],
    tiles = [],
    beside: besideTask,
    front = 0,
    focus,
    whole,
    columns,
    width,
    height,
  } = shown ?? {}
  // Two columns with a Thread and a Pane beside it, else one. The Thread
  // takes the left whole, under its own head; the right is the side
  // panel, its tabs in the head's row over the Pane in front (rows 36 to
  // 38), a line between the two. A Pane alone has no tab: its header
  // names it. A side the view keeps whole has the card to itself: the
  // Agent's, as the Person hid the panel, or the panel's (row 38).
  // A Pane over the whole window has the card's room alone, under its
  // own header: no tabs, no Agent beside it (row 97).
  const zoom = every.some((entry) => entry.id === zoomed) ? zoomed : undefined
  // The Task it showed before, which the key goes back to, and the way
  // back in its head (#4264): kept as it draws, once a Task closed passed
  // over for the one before it.
  const [was, setWas] = useState<Before>(() => ({
    follows: cardFollowed().follows,
  }))
  const followed = cardFollowed()
  const seen = nextBefore(
    was,
    lead?.id,
    (id) => every.some((entry) => entry.id === id),
    {
      follows: followed.follows,
      to: lead && followed.to?.(lead) ? lead.id : undefined,
    }
  )
  if (seen !== was) setWas(seen)
  const to = every.find((entry) => entry.id === seen.before)
  // The way back stands in the head of a Task a link in a chat opened,
  // until the Person leaves it: the head is quiet else.
  const back = useMemo(
    () =>
      to &&
      seen.linked !== undefined && (
        <Back to={to} run={() => frame.run("group.before")} />
      ),
    [to, seen.linked, frame]
  )
  // The Task in a window of its own: its Agent's head says so here,
  // across the card, and its panel is there, with no way to it here.
  const left = lead !== undefined && away.has(lead.id)
  const sides =
    zoom === undefined && thread !== undefined && panes.length > 0 && !left
  const hides = whole === "agent" || left
  const beside = sides && whole === undefined
  const tabs = zoom === undefined && !hides && (sides || panes.length > 1)
  const side = beside ? "col-start-2 border-l" : undefined
  // The panel split in two (row 39): the lower tile under its own tabs.
  const [upper, lower] = tabs && sides ? tiles : [{ panes, front }]
  const { carry, lift } = useCarry(
    card,
    (entry) => tabMoved(workspaces, leads, entry, "below") !== undefined,
    (entry, spot) => {
      const plan = tabMoved(workspaces, leads, entry, spot)
      if (plan) void own.arrange(plan)
    },
    tiles.map((tile) => tile.panes.map((pane) => pane.id).join()).join(" ")
  )
  // With the mod held, a press on a Pane carries its tab, as one on the
  // tab does; a page lets the mouse through to it (#4415).
  const holdsMod = useHoldsMod()
  // The Agent's Thread has a place in the side panel, its first tab, for
  // its Task details (row 44; the kit's `Aside`): the Thread draws them
  // there, the card says whether they are in front. They are asked for
  // by the Thread's own button or the tab, for the Task on screen, and a
  // Task opens on its Pane.
  // The place is an element of the card's own from its first drawing,
  // hung where the panel's body is: the Thread never draws its card
  // elsewhere for a moment first.
  const [place] = useState(() => {
    const element = document.createElement("div")
    element.className = "contents"
    return element
  })
  const hang = useCallback(
    (host: HTMLElement | null) => void host?.append(place),
    [place]
  )
  const [detailed, setDetailed] = useState<string>()
  // Asked for, they stay while the focus stays in their Agent: gone to
  // a Pane, by a click or a key, or to another Task, they are put back,
  // so coming back shows the Pane, never the details by themselves. The
  // panel hidden and shown again keeps them, as it keeps its Pane.
  const [focusWas, setFocusWas] = useState(focus)
  if (focusWas !== focus) {
    setFocusWas(focus)
    if (focus !== detailed) setDetailed(undefined)
  }
  const agentId = thread?.id
  const details = detailsFront(
    agentId !== undefined && detailed === agentId,
    beside,
    focus === agentId
  )
  const places = zoom
    ? new Map([[zoom, "row-span-2"]])
    : new Map([
        [
          whole === "panel" ? undefined : thread?.id,
          "col-start-1 row-span-full row-start-1",
        ],
        [
          hides || details ? undefined : upper?.panes[upper.front]?.id,
          // Its cell said, as the place below stands there too.
          cn(side ?? "col-start-1", tabs ? "row-start-2" : "row-span-2"),
        ],
        [lower?.panes[lower.front]?.id, cn(side, "row-start-4")],
      ])
  // A question whose Pane the card shows no more goes with it: another
  // Task come to, its side hidden, or the Pane closed by someone else.
  const lost = asked !== undefined && !places.has(asked.entry)
  useEffect(() => {
    if (lost) closing.answer(false)
  }, [lost, asked, closing])
  // The Agent's column as wide as the Person dragged it, which is its
  // column's width, the engine's to keep; none asks for the look's.
  const agent = columns?.thread
  const size = (width: Width | undefined) =>
    agent !== undefined && void own.arrange(sized(agent, width))
  // The split panel's tiles as high as the Person dragged their line,
  // which the upper tile's column keeps (#4201); none asks for halves.
  const upperColumn = lower ? columns?.upper : undefined
  const sizeTiles = (height: Width | undefined) =>
    upperColumn !== undefined && void own.arrange(tiled(upperColumn, height))
  // What + opens joins the Group, from its Thread, else the Pane in front.
  const from = lead ?? panes[front]
  const kept = useMemo(
    () => closedIn(shownFrom(workspaces), identityOf),
    [workspaces]
  )
  const plus = useMemo(
    () =>
      from && (
        <Opens modules={modules} from={from} closed={kept} frame={frame} />
      ),
    [from, modules, kept, frame]
  )
  // The lower tile's own + opens in it, from its last Pane (row 40).
  const last = lower?.panes.at(-1)
  const plusBelow = useMemo(
    () => last && <Opens modules={modules} from={last} frame={own} />,
    [last, modules, own]
  )
  // Shown, the details leave the focus in the Agent, and a panel hidden
  // comes back for them, once: what brings it back is a toggle, and a
  // second press while the focus is still on its way to the Agent, as
  // while another machine's engine answers, would hide it again. Put
  // back, the Pane in front shows again. A card that draws no row has
  // no tab, and is not asked in front of the Pane.
  const filling = useRef(false)
  const askDetails = useCallback(
    (shown: boolean) => {
      if (agentId === undefined) return
      if (shown && beside && !place.querySelector("section:not(:empty)")) return
      setDetailed(shown ? agentId : undefined)
      if (!shown) return
      if (!hides) return void own.focus(agentId)
      if (filling.current) return
      filling.current = true
      void fill(own, agentId).finally(() => {
        filling.current = false
      })
    },
    [agentId, beside, place, hides, own]
  )
  const aside = useMemo<AsidePlace | null>(
    () =>
      sides
        ? { element: beside ? place : null, front: details, ask: askDetails }
        : null,
    [sides, beside, place, details, askDetails]
  )
  // The Agent alone across the card ends its head with the way to what
  // stands beside it: the panel it hides, or + while it has none.
  const unseen = hides && panes.some(marked)
  const head = useMemo(
    () =>
      left ? undefined : hides && agent !== undefined ? (
        <Side hidden marked={unseen} onClick={() => void fill(own, agentId)} />
      ) : (
        plus
      ),
    [left, hides, unseen, agent, agentId, own, plus]
  )
  return (
    <>
      {/* The one surface: its tiles draw none of their own. */}
      <div
        ref={card}
        data-next-card=""
        // Two sides, so one may have the card whole (`cardSides`).
        data-card-sides={columns !== undefined || undefined}
        // The Task it showed before, for its key (`cardBefore`).
        data-before={to?.id}
        inert={covered !== false}
        className={cn(
          covered === "across" && "invisible",
          "absolute inset-x-2 top-0 bottom-2 grid overflow-hidden",
          SURFACE,
          lower
            ? "grid-rows-[auto_var(--split-drag,var(--split-rows))]"
            : "grid-rows-[auto_minmax(0,1fr)]",
          // The place holds a row the Thread drew: the details' tab reads
          // it (`Tabs.tsx`).
          beside
            ? "grid-cols-[var(--agent-drag,var(--agent-width))_minmax(0,1fr)] has-[[data-aside]_section:not(:empty)]:[--details-tab:flex]"
            : "grid-cols-1"
        )}
        style={
          {
            ...(width !== undefined && { [AGENT_WIDTH]: drawAt(width) }),
            ...(lower && { [SPLIT_ROWS]: rowsOf(height ?? 0.5) }),
          } as CSSProperties
        }
      >
        {shown === undefined && <Nothing />}
        {asked && !lost && <Asks asked={asked} closing={closing} />}
        {beside && columns && (
          // A border of its own for each Task: another's width is no step.
          <Border
            key={agent}
            sizes="agent"
            card={card}
            share={width}
            draw={drawAt}
            onWidth={size}
          />
        )}
        {tabs && (
          <div className={cn("flex min-w-0 items-center pr-2", side)}>
            <CardTabs
              entries={upper?.panes ?? panes}
              active={details || !upper ? -1 : upper.front}
              details={beside ? aside : null}
              focused={keys && focus === upper?.panes[upper.front]?.id}
              lead={lead?.id}
              beside={besideTask?.id}
              called={called}
              marked={marked}
              frame={own}
              carry={carry}
              onLift={sides ? lift : undefined}
            />
            {plus}
            {columns && (
              <div className="ml-auto flex shrink-0 items-center gap-0.5 pl-2">
                <Whole
                  on={whole === "panel"}
                  onClick={() => void fill(own, panes[front]?.id)}
                />
                <Side hidden={false} onClick={() => void fill(own, agentId)} />
              </div>
            )}
          </div>
        )}
        {lower && (
          <div
            className={cn(
              "row-start-3 flex min-w-0 items-center border-t pr-2",
              side
            )}
          >
            <CardTabs
              entries={lower.panes}
              active={lower.front}
              details={null}
              focused={keys && focus === lower.panes[lower.front]?.id}
              lead={lead?.id}
              beside={besideTask?.id}
              called={called}
              marked={marked}
              frame={own}
              tile={1}
              carry={carry}
              onLift={lift}
            />
            {plusBelow}
          </div>
        )}
        {upperColumn !== undefined && (
          // In the lower tabs' grid area, at their top: the line between
          // the two tiles. A border of its own for each Task.
          <Border
            key={upperColumn}
            sizes="tiles"
            card={card}
            share={height}
            draw={rowsOf}
            onWidth={sizeTiles}
            className={cn("row-start-3", side ? "col-start-2" : "col-start-1")}
          />
        )}
        {/* While a tab is carried over a whole panel, where it would split
          it: faint from the first move, as no Person guessed a tab goes
          down (row 51). */}
        {carry?.splits && (
          <div
            aria-hidden
            data-splits={carry.spot === "below" ? "over" : ""}
            className={cn(
              "pointer-events-none z-raised m-2 mt-0 grid h-1/2 place-items-center self-end rounded-card border border-dashed border-foreground/40 bg-foreground/5 text-meta opacity-45 transition-opacity duration-(--dur-fast) ease-(--ease) data-[splits=over]:opacity-100",
              beside ? "col-start-2" : "col-start-1",
              "row-start-2"
            )}
          >
            Drop here: below
          </div>
        )}
        {/* The Thread's place in the panel: under the tabs, where the Pane
          in front stands while the details are not. */}
        {beside && (
          <div
            ref={hang}
            data-aside=""
            role="tabpanel"
            aria-label="Task details"
            className={cn(
              side,
              "row-start-2 min-h-0 overflow-y-auto p-2",
              !details && "hidden"
            )}
          />
        )}
        {every.map((entry) => {
          const place = places.get(entry.id)
          return (
            <div
              key={entry.id}
              className={cn(
                "min-h-0 min-w-0 flex-col",
                place ? "flex" : "hidden",
                place
              )}
              onPointerDownCapture={(event) => {
                if (!holdsMod(event) || !lift(event, entry.id)) return
                event.preventDefault()
                event.stopPropagation()
              }}
            >
              <Aside value={entry === thread ? aside : null}>
                <PaneFrame
                  entry={entry}
                  modules={modules}
                  focused={keys && focus === entry.id}
                  // Covered, it keeps the frame of the one the focus comes
                  // back to, as a Strip's.
                  selected={focus === entry.id}
                  marked={marked(entry)}
                  away={away.has(entry.id)}
                  item={item(entry)}
                  project={projectOf(entry.project)}
                  // A Pane alone names its Project: nothing stands beside
                  // it. A tab's is its Task's. A hidden one is told nothing of
                  // the card shown, so going between Tasks draws it no more.
                  mixed={place !== undefined && !tabs}
                  frame={own}
                  actions={
                    !place
                      ? undefined
                      : entry === lead && !zoom
                        ? tabs
                          ? undefined
                          : head
                        : doors.get(entry.id)
                  }
                  hidden={!place}
                  noRoom={one}
                  back={entry === lead ? back : undefined}
                  card={
                    !place
                      ? "tab"
                      : entry === lead
                        ? "lead"
                        : tabs
                          ? "tab"
                          : "whole"
                  }
                />
              </Aside>
            </div>
          )
        })}
      </div>
    </>
  )
})

/** The card with no Pane in focus: what starts one, and the way back to
 * the window the Person knows, while this one is built beside it. */
function Nothing() {
  const run = useRun()
  const key = useKeyLabel()("pane.new")
  return (
    <section className="row-span-2 flex min-w-0">
      <Empty>
        <EmptyHeader>
          <EmptyMedia variant="mark">
            <BandaMark variant="logo" state="rest" playful={0} />
          </EmptyMedia>
          <EmptyTitle>Nothing open</EmptyTitle>
          <EmptyDescription>
            Pick a Task at the left, or start one.
          </EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button variant="outline" size="sm" onClick={() => run("pane.new")}>
            New{key && <span className="opacity-60">{key}</span>}
          </Button>
          <Button variant="link" size="sm" onClick={() => run("window.next")}>
            Back to the window you know
          </Button>
        </EmptyContent>
      </Empty>
    </section>
  )
}
