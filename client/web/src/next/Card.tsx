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
import { useRun } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@banda/ui/components/empty"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { cn } from "@banda/ui/lib/utils"
import { memo, useEffect, useLayoutEffect, useMemo, useRef } from "react"
import { leads } from "../registry"
import { cardOf, sided } from "../tiling/card"
import { useTiled } from "../tiling/kept"
import { current, entries, type Entry, type Workspaces } from "../tiling/model"
import { type Frame, PaneFrame } from "../tiling/PaneFrame"
import { type Shows, useShows } from "../tiling/shows"
import { drawnCard } from "../tiling/tiles"
import { useNarrow } from "../window/narrow"
import { Opens, Side, Whole } from "./Panel"
import { CardTabs } from "./Tabs"

/** The Agent's column at its least, in rem, as `--agent-width` has it
 * (`Card.test.ts` holds the two together). */
export const AGENT_LEAST = 21.25
/** The least room two sides need: that, a Pane 20 rem wide beside it (row
 * 52), and the card's own padding and borders, 1.5 rem at the most. */
const TWO_SIDES = AGENT_LEAST + 20 + 1.5

const asIs = (workspaces: Workspaces) => workspaces

export const Card = memo(function Card({
  modules,
  projectOf,
  shows,
  marked,
  away,
  frame,
  covered,
  inset,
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
  /** The drawer or the overview is over it: it takes no key and no
   * click, and no tile of its has the focus. */
  covered: boolean
  /** How wide the sidebar beside it is, in rem; 0 with none. */
  inset: number
}) {
  const workspaces = useTiled(asIs)
  const workspace = current(workspaces)
  // Every Pane there is: each stays drawn, and an App lists what it shows.
  const all = useMemo(
    () => ({ columns: workspaces.list.flatMap((one) => one.columns) }),
    [workspaces]
  )
  const every = useMemo(() => entries(workspaces), [workspaces])
  const { item, called } = useShows(shows, all)
  // With no room for two sides, every Pane is a tab, the Thread first.
  const one = useNarrow(TWO_SIDES, inset)
  const shown = useMemo(() => cardOf(workspace, leads, one), [workspace, one])
  // The card's Panes stand on no workspace the Person sees: no Pane menu
  // of the Tiling's moves, and no header's double click (`Frame.stand`).
  const own = useMemo<Frame>(() => ({ ...frame, stand: undefined }), [frame])
  // Each tile is told whether it shows, as the Strip tells its own (ADR
  // 0088, decision 4): a Pane behind another tab draws nothing.
  const card = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (card.current) drawnCard(card.current)
  })
  const {
    thread,
    lead,
    panes = [],
    front = 0,
    focus,
    whole,
    columns,
    left = [],
  } = shown ?? {}
  // Two columns with a Thread and a Pane beside it, else one. The Thread
  // takes the left whole, under its own head; the right is the side
  // panel, its tabs in the head's row over the Pane in front (rows 36 to
  // 38), a line between the two. A Pane alone has no tab: its header
  // names it. A side the engine keeps whole has the card to itself: the
  // Agent's, as the Person hid the panel, or the panel's (row 38).
  const sides = thread !== undefined && panes.length > 0
  const beside = sides && whole === undefined
  const tabs = whole !== "agent" && (sides || panes.length > 1)
  const side = beside ? "col-start-2 border-l" : undefined
  const places = new Map([
    [
      whole === "panel" ? undefined : thread?.id,
      "col-start-1 row-span-2 row-start-1",
    ],
    [
      whole === "agent" ? undefined : panes[front]?.id,
      cn(side, tabs ? "row-start-2" : "row-span-2"),
    ],
  ])
  // A side whole is its column's, the engine's to keep: the buttons ask
  // what Mod+F asks with the focus there (`sided`). The side asked for
  // has the focus first, so it is the one the card reads.
  const fill = (entry: Entry | undefined, column: string, full: boolean) => {
    if (entry) void own.focus(entry.id)
    void own.arrange(sided(column, full))
  }
  // A side the Person left is whole no more, whatever took the focus
  // from it: a tab, a key, the sidebar. So the panel hidden stays shown
  // once a Pane of it was gone to, and one whole is beside the Agent
  // again.
  const gone = left.join(" ")
  useEffect(() => {
    for (const column of gone ? gone.split(" ") : [])
      void own.arrange(sided(column, false))
  }, [gone, own])
  // What + opens joins the Group, from its Thread, else the Pane in front.
  const from = lead ?? panes[front]
  const plus = from && <Opens modules={modules} from={from} frame={own} />
  // The Agent alone across the card ends its head with the way to what
  // stands beside it: the panel it hides, or + while it has none.
  const hides = whole === "agent"
  const unseen = hides && panes.some(marked)
  const agent = columns?.thread
  const head = useMemo(
    () =>
      hides && agent !== undefined ? (
        <Side
          hidden
          marked={unseen}
          onClick={() => fill(thread, agent, false)}
        />
      ) : (
        plus
      ),
    // `fill` and `plus` change with these alone.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [hides, unseen, agent, thread, from, modules, own]
  )
  return (
    // The one surface: its tiles draw none of their own.
    <div
      ref={card}
      data-next-card=""
      inert={covered}
      className={cn(
        "absolute inset-x-2 top-0 bottom-2 grid grid-rows-[auto_minmax(0,1fr)] overflow-hidden rounded-tile border-(length:--tile-border) border-focus-inactive bg-tile shadow-tile",
        beside ? "grid-cols-[var(--agent-width)_minmax(0,1fr)]" : "grid-cols-1"
      )}
    >
      {shown === undefined && <Nothing />}
      {tabs && (
        <div className={cn("flex min-w-0 items-center pr-2", side)}>
          <CardTabs
            entries={panes}
            active={front}
            focused={!covered && focus === panes[front]?.id}
            lead={lead?.id}
            called={called}
            marked={marked}
            frame={own}
          />
          {plus}
          {columns && (
            <div className="ml-auto flex shrink-0 items-center gap-0.5 pl-2">
              <Whole
                on={whole === "panel"}
                onClick={() =>
                  fill(panes[front], columns.panel, whole !== "panel")
                }
              />
              <Side
                hidden={false}
                onClick={() => fill(thread, columns.thread, true)}
              />
            </div>
          )}
        </div>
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
          >
            <PaneFrame
              entry={entry}
              modules={modules}
              focused={!covered && focus === entry.id}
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
              actions={place && entry === lead && !tabs ? head : undefined}
              hidden={!place}
              noRoom={one}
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
          </div>
        )
      })}
    </div>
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
          <EmptyTitle>Nothing open</EmptyTitle>
          <EmptyDescription>
            Pick a Task at the left, or start one.
          </EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button onClick={() => run("pane.new")}>
            New{key && <span className="text-meta opacity-70">{key}</span>}
          </Button>
          <Button variant="link" onClick={() => run("window.next")}>
            Back to the window you know
          </Button>
        </EmptyContent>
      </Empty>
    </section>
  )
}
