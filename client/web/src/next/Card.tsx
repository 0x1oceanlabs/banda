/**
 * The new window's one card, beside the sidebar (#2742, rows 35 and 37):
 * the Group the focus is in, its Thread, the Agent's column, at the left
 * and its other Panes tabs at the right, one in front; a Pane in no Group
 * alone across it. What it shows the engine arranged (`shown.ts`); it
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
import { useLayoutEffect, useMemo, useRef } from "react"
import { leads } from "../registry"
import { useTiled } from "../tiling/kept"
import {
  current,
  type Entry,
  type Workspace,
  type Workspaces,
} from "../tiling/model"
import { type Frame, PaneFrame } from "../tiling/PaneFrame"
import { type Shows, useShows } from "../tiling/shows"
import { Tabs } from "../tiling/Tabs"
import { drawnCard } from "../tiling/tiles"
import { useNarrow } from "../window/narrow"
import { shownOf } from "./shown"

/** The least room two sides need, in rem: the Agent's column at its
 * least (`--agent-width`) and a Pane 20 rem wide beside it (row 52). */
const TWO_SIDES = 41.25

const whole = (workspaces: Workspaces) => workspaces

export function Card({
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
  const workspaces = useTiled(whole)
  const workspace = current(workspaces)
  // Every Pane there is, for what an App lists of each.
  const all = useMemo<Workspace>(
    () => ({
      id: "",
      columns: workspaces.list.flatMap((one) => one.columns),
      focus: 0,
    }),
    [workspaces]
  )
  const { item, called } = useShows(shows, all)
  // With no room for two sides, every Pane is a tab, the Thread first.
  const one = useNarrow(TWO_SIDES, inset)
  const shown = useMemo(() => shownOf(workspace, leads, one), [workspace, one])
  // The card's Panes stand on no workspace the Person sees: no Pane menu
  // of the Tiling's moves, and no header's double click (`Frame.stand`).
  const own = useMemo<Frame>(() => ({ ...frame, stand: undefined }), [frame])
  // Each tile is told whether it shows, as the Strip tells its own (ADR
  // 0088, decision 4): a Pane behind another tab draws nothing.
  const card = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (card.current) drawnCard(card.current)
  })
  const { thread, panes = [], front = 0, focus } = shown ?? {}
  const beside = thread !== undefined && panes.length > 0
  // A single Pane has no tab row (row 8).
  const tabs = panes.length > 1
  const right = cn(
    beside ? "col-start-2" : "col-start-1",
    tabs ? "row-start-2" : "row-span-2 row-start-1"
  )
  return (
    <div
      ref={card}
      data-next-card=""
      inert={covered}
      className={cn(
        "absolute inset-0 grid grid-rows-[auto_minmax(0,1fr)] gap-x-(--gap-inner) gap-y-1 px-2 pb-2",
        beside ? "grid-cols-[var(--agent-width)_minmax(0,1fr)]" : "grid-cols-1"
      )}
    >
      {shown === undefined && <Nothing />}
      {tabs && (
        <div className={beside ? "col-start-2" : "col-start-1"}>
          <Tabs
            entries={panes}
            active={front}
            focused={focus !== thread?.id}
            called={called}
            marked={marked}
            frame={own}
          />
        </div>
      )}
      {all.columns.flatMap((column) =>
        column.entries.map((entry) => {
          const left = entry.id === thread?.id
          const here = left || entry.id === panes[front]?.id
          return (
            <div
              key={entry.id}
              data-next-thread={left ? "" : undefined}
              className={cn(
                "min-h-0 min-w-0 flex-col",
                here ? "flex" : "hidden",
                left && "col-start-1 row-span-2 row-start-1",
                here && !left && right
              )}
            >
              <PaneFrame
                entry={entry}
                modules={modules}
                focused={!covered && focus === entry.id}
                marked={marked(entry)}
                away={away.has(entry.id)}
                item={item(entry)}
                project={projectOf(entry.project)}
                // The card names its Project always: nothing stands
                // beside it.
                mixed
                frame={own}
                hidden={!here}
                noRoom={one}
              />
            </div>
          )
        })
      )}
    </div>
  )
}

/** The card with no Pane in focus: what starts one, and the way back to
 * the window the Person knows, while this one is built beside it. */
function Nothing() {
  const run = useRun()
  const key = useKeyLabel()("pane.new")
  return (
    <section className="row-span-2 flex min-w-0 rounded-tile bg-tile shadow-tile">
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
