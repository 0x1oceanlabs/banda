/**
 * The new window's one card, beside the sidebar (#2742, rows 35 and 37):
 * the Group the focus is in, its Thread, the Agent's column, at the left and its other
 * Panes tabs at the right, one in front; a Pane in no Group alone across
 * it. What it shows the engine arranged (`shown.ts`); it draws with the
 * tile whoever draws a Pane uses (`PaneFrame`), so a Thread and its
 * composer are the agents App's, found by the registry. It keeps nothing:
 * a tab's click is the frame's focus, as a Deck's.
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
import { useTiled } from "../tiling/kept"
import { current, type Entry } from "../tiling/model"
import { type Frame, PaneFrame } from "../tiling/PaneFrame"
import { type Shows, useShows } from "../tiling/shows"
import { Tabs } from "../tiling/Tabs"
import { drawnCard } from "../tiling/tiles"
import { shownOf } from "./shown"

/** What the Window's root hands whoever draws its Panes, the old layout
 * and this one alike. */
export type Tiles = {
  modules: readonly string[]
  projectOf: (project: ProjectId) => ProjectSummary | undefined
  /** The Tiling's port: whether a Pane shows an Item, and how it calls. */
  shows: Shows
  /** An Agent opened it, and the Person has not looked at it yet. */
  marked: (entry: Entry) => boolean
  /** The Panes in windows of their own. */
  away: ReadonlySet<string>
  frame: Frame
}

export function Card({
  modules,
  projectOf,
  shows,
  marked,
  away,
  frame,
  narrow,
}: Tiles & {
  /** The window has no room for two side by side, as a phone's. */
  narrow: boolean
}) {
  const workspace = useTiled(current)
  const { item, called } = useShows(shows, workspace)
  const shown = useMemo(() => shownOf(workspace, item), [workspace, item])
  // Each tile is told whether it shows, as the Strip tells its own (ADR
  // 0088, decision 4): a Pane behind another tab draws nothing.
  const card = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (card.current) drawnCard(card.current)
  })
  if (shown === undefined) return <Nothing />
  const { thread, panes, front, focus } = shown
  // With no room for two, the side the focus is in is drawn alone, the
  // other kept as a tab behind is.
  const one = narrow && thread !== undefined && panes.length > 0
  const hides = one ? (focus === thread.id ? "panes" : "thread") : undefined
  const tile = (entry: Entry, hidden = false) => (
    <PaneFrame
      key={entry.id}
      entry={entry}
      modules={modules}
      focused={focus === entry.id}
      marked={marked(entry)}
      away={away.has(entry.id)}
      item={item(entry)}
      project={projectOf(entry.project)}
      // The card names its Project always: nothing stands beside it.
      mixed
      frame={frame}
      hidden={hidden}
      noRoom={narrow}
    />
  )
  return (
    <div
      ref={card}
      data-next-card=""
      className="absolute inset-0 flex gap-(--gap-inner) px-2 pb-2"
    >
      {thread && (
        <div
          data-next-agent=""
          className={cn(
            "flex-col",
            hides === "thread" ? "hidden" : "flex",
            panes.length > 0 && !one
              ? "w-(--agent-width) shrink-0"
              : "min-w-0 flex-1"
          )}
        >
          {tile(thread, hides === "thread")}
        </div>
      )}
      {panes.length > 0 && (
        <div
          data-next-panes=""
          className={cn(
            "min-w-0 flex-1 flex-col gap-1",
            hides === "panes" ? "hidden" : "flex"
          )}
        >
          {/* A single Pane has no tab row (row 8). */}
          {panes.length > 1 && (
            <Tabs
              entries={panes}
              active={front}
              focused={focus !== thread?.id}
              called={called}
              marked={marked}
              frame={frame}
            />
          )}
          {panes.map((entry, at) =>
            tile(entry, hides === "panes" || at !== front)
          )}
        </div>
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
    <div data-next-card="" className="absolute inset-0 flex px-2 pb-2">
      <section className="flex min-w-0 flex-1 rounded-tile bg-tile shadow-tile">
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
    </div>
  )
}
