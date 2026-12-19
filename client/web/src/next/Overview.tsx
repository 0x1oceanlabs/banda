/**
 * The new window's overview (#2742, row 99; Alt+O): every open Task a
 * small card over the window, its mark, its Project and its Panes, and
 * the Panes in no Group apart below. A field at the top finds by name;
 * the arrows move the pick, ↵ or a click goes there, as the sidebar's row
 * goes (`pane.pick`), and the overview closes. What it draws is the
 * Tiling's (`groupsOf`); it keeps only the pick and what is typed.
 *
 * The old window keeps its own overview, the workspaces' strips
 * (`tiling/Overview.tsx`; ADR 0188, decision 7). Both are drawn after
 * the pages' layer, as every cover is (`window/Overviews.tsx`, #4418).
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import { BandaMark, MARK_WORDS } from "@banda/ui/components/banda-mark"
import { Empty, EmptyTitle } from "@banda/ui/components/empty"
import { HEADING, HeadingCount } from "@banda/ui/components/heading"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { projectLabel } from "@banda/ui/lib/projects"
import { cn } from "@banda/ui/lib/utils"
import { SearchIcon } from "lucide-react"
import {
  type KeyboardEvent,
  useCallback,
  useMemo,
  useRef,
  useState,
} from "react"
import { leads, nameOf, useSaid } from "../registry"
import { type Group, groupsOf } from "../tiling/card"
import { useKeptNames } from "../tiling/kept"
import type { Entry, Workspaces } from "../tiling/model"
import type { Frame } from "../tiling/PaneFrame"
import { type Shows, useShows } from "../tiling/shows"

/** The Panes a card names under its head; the rest as a count. */
const NAMED = 3

export function Overview({
  workspaces,
  shows,
  projectOf,
  frame,
  onClose,
}: {
  workspaces: Workspaces
  /** The Tiling's port: how a Thread calls the Person, as its tab shows. */
  shows: Shows
  projectOf: (project: ProjectId) => ProjectSummary | undefined
  frame: Frame
  onClose: () => void
}) {
  const groups = useMemo(() => groupsOf(workspaces, leads), [workspaces])
  const all = useMemo(
    () => ({ columns: workspaces.list.flatMap((one) => one.columns) }),
    [workspaces]
  )
  const { called } = useShows(shows, all)
  const said = useSaid()
  const names = useKeptNames()
  const key = useKeyLabel()("overview.toggle")
  const label = useCallback(
    (entry: Entry) =>
      nameOf(entry.pane, said.get(entry.id), names.get(entry.id)),
    [said, names]
  )
  const [find, setFind] = useState("")
  // The Tasks first, then the Panes of none, as the two sections stand.
  const { found, tasks } = useMemo(() => {
    const words = find.trim().toLowerCase()
    const finds = (group: Group) =>
      !words ||
      [group.lead, ...group.panes].some(
        (entry) => entry && label(entry).title.toLowerCase().includes(words)
      )
    const shown = groups.filter(finds)
    const led = shown.filter((group) => group.lead)
    return {
      found: [...led, ...shown.filter((group) => !group.lead)],
      tasks: led.length,
    }
  }, [groups, find, label])
  const [picked, setPicked] = useState(() =>
    Math.max(
      0,
      found.findIndex((group) => group.on)
    )
  )
  const at = Math.max(0, Math.min(picked, found.length - 1))
  const grid = useRef<HTMLDivElement>(null)

  const go = (group: Group | undefined) => {
    const entry = group?.lead ?? group?.panes[0]
    if (!entry) return
    frame.run("pane.pick", { entry: entry.id })
    onClose()
  }
  // Up and down go to the card nearest above or below, as the grid
  // draws them, its sections' headings between.
  const cards = () => [
    ...(grid.current?.querySelectorAll("[data-overview-card]") ?? []),
  ]
  const row = (down: boolean) => {
    const rects = cards().map((card) => card.getBoundingClientRect())
    const from = rects[at]
    if (!from) return at
    let best = at
    let near = Infinity
    rects.forEach((card, c) => {
      const by = down ? card.top - from.top : from.top - card.top
      if (by <= 0) return
      const far = by * 1e4 + Math.abs(card.left - from.left)
      if (far < near) [best, near] = [c, far]
    })
    return best
  }
  const onKeyDown = (event: KeyboardEvent) => {
    const to = {
      ArrowLeft: () => at - 1,
      ArrowRight: () => at + 1,
      ArrowUp: () => row(false),
      ArrowDown: () => row(true),
    }[event.key]
    if (to) {
      event.preventDefault()
      const next = Math.max(0, Math.min(found.length - 1, to()))
      setPicked(next)
      // A card the keys pick is in sight; one the mouse picks is already.
      cards()[next]?.scrollIntoView({ block: "nearest" })
    } else if (event.key === "Enter") {
      event.preventDefault()
      go(found[at])
    } else if (event.key === "Escape") {
      event.preventDefault()
      onClose()
    }
  }

  const card = (group: Group, g: number) => {
    const head = group.lead ?? group.panes[0]
    const { title, Icon } = label(head)
    const call = group.lead && called(group.lead)
    const rest = group.lead ? group.panes : group.panes.slice(1)
    return (
      <button
        key={head.id}
        type="button"
        data-overview-card={head.id}
        aria-current={g === at}
        className={cn(
          "flex min-w-0 flex-col gap-1 rounded-tile border bg-tile p-3 text-left text-ui outline-none",
          g === at && "ring-2 ring-ring"
        )}
        onMouseDown={(event) => event.preventDefault()}
        onMouseEnter={() => setPicked(g)}
        onClick={() => go(group)}
      >
        <span className="flex min-w-0 items-center gap-1.5">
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
          <span className="min-w-0 truncate font-medium">{title}</span>
        </span>
        <span className="flex min-w-0 gap-2 text-meta text-muted-foreground">
          <span className="truncate">
            {projectLabel(projectOf(head.project))}
          </span>
          {call && <span className="shrink-0">{MARK_WORDS[call]}</span>}
        </span>
        {rest.length > 0 && (
          <span className="mt-1 flex min-w-0 flex-col gap-1 text-meta text-muted-foreground">
            {rest.slice(0, NAMED).map((pane) => {
              const one = label(pane)
              return (
                <span
                  key={pane.id}
                  className="flex min-w-0 items-center gap-1.5"
                >
                  {one.Icon && <one.Icon className="size-3 shrink-0" />}
                  <span className="truncate">{one.title}</span>
                </span>
              )
            })}
            {rest.length > NAMED && <span>+{rest.length - NAMED} more</span>}
          </span>
        )}
      </button>
    )
  }

  const section = (heading: string, from: number, to: number) =>
    to > from && (
      <section className="flex flex-col gap-3">
        {/* At the grid's edge, over it. */}
        <h3 className={cn(HEADING, "p-0")}>
          {heading}
          <HeadingCount count={to - from} />
        </h3>
        <div className="grid auto-rows-fr grid-cols-[repeat(auto-fill,minmax(15rem,1fr))] gap-3">
          {found.slice(from, to).map((group, g) => card(group, from + g))}
        </div>
      </section>
    )

  return (
    <div
      role="dialog"
      aria-label="Overview of every window"
      data-overview=""
      // The window's keys work over it, as Alt+O, and the Sheet goes
      // (`Sheet.tsx`), as over the old window's overview.
      data-overview-state="open"
      data-window-keys=""
      tabIndex={-1}
      onKeyDown={onKeyDown}
      className="absolute inset-0 flex flex-col gap-3 overflow-y-auto bg-desk p-4"
    >
      <div className="flex items-center gap-3 text-ui text-muted-foreground">
        <label className="flex h-8 w-full max-w-sm items-center gap-2 rounded-control border bg-tile px-2.5">
          <SearchIcon className="size-3.5 shrink-0" />
          <input
            autoFocus
            value={find}
            placeholder="Find a Task or a Pane"
            aria-label="Find a Task or a Pane"
            className="min-w-0 flex-1 bg-transparent text-foreground outline-none"
            onChange={(event) => {
              setFind(event.target.value)
              setPicked(0)
            }}
          />
        </label>
        <span className="ml-auto shrink-0">
          {key ? `${key} or Esc` : "Esc"}: back
        </span>
      </div>
      {found.length === 0 && (
        <Empty>
          <EmptyTitle>Nothing open by that name</EmptyTitle>
        </Empty>
      )}
      {/* Every card of a section is as tall as its tallest, so a row
          stands even and so does the next (#3590). */}
      <div ref={grid} className="flex flex-col gap-3">
        {section("Open", 0, tasks)}
        {section("Panes of no Task", tasks, found.length)}
      </div>
    </div>
  )
}
