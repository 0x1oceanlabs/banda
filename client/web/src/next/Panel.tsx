/**
 * The side panel's buttons, in the card's head (#2742, row 38; ADR
 * 0188): + opens a Pane beside the Agent, ⤢ gives the panel the whole
 * card and back, ◨ hides the panel and shows it. They keep nothing: a
 * pick is the Pane's own open into the Group (`handleOf`), and a side
 * whole is what this device looks at (`View.whole`, read by `cardOf`). A click
 * leaves the focus in the tile, as a tab's does. + ends with what the
 * Task closed last, while the engine keeps one (row 56): the line runs
 * the action its key runs (`pane.reopen`).
 */
import type { Closed } from "@banda/contract/workspaces"
import { HostsContext, usePaneOn, useReach } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { cn } from "@banda/ui/lib/utils"
import { paneHost } from "@banda/ui/pane"
import {
  ExpandIcon,
  Maximize2Icon,
  Minimize2Icon,
  PanelRightIcon,
  PlusIcon,
  RotateCcwIcon,
  ShrinkIcon,
  SquareArrowOutUpRightIcon,
} from "lucide-react"
import { memo, type ReactNode, useContext, useMemo } from "react"
import { othersOf } from "../launcher"
import { KINDS, nameOf } from "../registry"
import { paneOf } from "../tiling/card"
import type { Entry } from "../tiling/model"
import { type Frame, handleOf, menuOf, useRunsFrom } from "../tiling/PaneFrame"

/** +: a menu of the Panes a Person can start, but a new Task, which is
 * New's; the list New's start offers as "or open" (`othersOf`). What
 * is picked opens as `from` opens a Pane of its own: into its Group, on
 * its Project's machine. What does not open there is dimmed, with why (ADR
 * 0106, decision 2), and every line while that machine is away, which the
 * Pane's own pill says. Its last line brings back the Pane the Task
 * `closed` last, by the name it had, with the key that does the same. */
export const Opens = memo(function Opens({
  modules,
  from,
  closed,
  frame,
}: {
  modules: readonly string[]
  from: Entry
  closed?: Closed
  frame: Frame
}) {
  const reach = useReach(from.project, paneHost(from.pane))
  const { host, shown } = reach
  const { runs } = useRunsFrom(from, reach, frame.run)
  const paneOn = usePaneOn()
  const keyOf = useKeyLabel()
  const kept = useContext(HostsContext)
  const there = host ? kept.modulesOf(host) : undefined
  const choices = othersOf(KINDS, there ?? modules, runs)
  const away = host !== undefined && shown?.state.state !== "live"
  if (choices.length === 0 && !closed) return null
  const was = closed && nameOf(paneOf(closed), undefined, closed.named)
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label="Open beside the Agent"
            title="Open beside the Agent"
            className="shrink-0 text-muted-foreground"
          />
        }
      >
        <PlusIcon />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        {choices.map(({ pane, kind, why }) => {
          const Icon = kind.icon
          return (
            <DropdownMenuItem
              key={pane.kind}
              disabled={away || why !== undefined}
              onClick={() =>
                handleOf(
                  frame,
                  from.id,
                  from.project,
                  from.pane.kind,
                  host ?? undefined,
                  paneOn
                ).open(pane, "group")
              }
            >
              <Icon />
              {kind.title(pane.args)}
              {why && <span className="ml-auto pl-4 text-small">{why}</span>}
            </DropdownMenuItem>
          )
        })}
        {was && (
          <>
            {choices.length > 0 && <DropdownMenuSeparator />}
            <DropdownMenuItem
              disabled={away}
              onClick={() => frame.run("pane.reopen")}
            >
              <RotateCcwIcon />
              <span className="max-w-72 min-w-0 truncate">
                Reopen {was.title}
              </span>
              <DropdownMenuShortcut>
                {keyOf("pane.reopen")}
              </DropdownMenuShortcut>
            </DropdownMenuItem>
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  )
})

/** A button of the two that act on the panel as it stands: pressed or
 * not, named by what a click does, and taking no focus from the tile. */
function Tool({
  says,
  pressed,
  className,
  onClick,
  children,
}: {
  says: string
  pressed: boolean
  className?: string
  onClick: () => void
  children: ReactNode
}) {
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      aria-label={says}
      aria-pressed={pressed}
      title={says}
      className={cn("shrink-0 text-muted-foreground", className)}
      onMouseDown={(event) => event.preventDefault()}
      onClick={onClick}
    >
      {children}
    </Button>
  )
}

/** ⤢: the side panel over the whole card, and back beside the Agent. */
export function Whole({ on, onClick }: { on: boolean; onClick: () => void }) {
  return (
    <Tool
      says={on ? "Back beside the Agent" : "The side panel over the card"}
      pressed={on}
      onClick={onClick}
    >
      {on ? <Minimize2Icon /> : <Maximize2Icon />}
    </Tool>
  )
}

/** ◨: hides the side panel, and shows it. Hidden, a dot says it holds
 * Panes, in the call's colour while one an Agent opened was not seen. */
export function Side({
  hidden,
  marked = false,
  onClick,
}: {
  hidden: boolean
  marked?: boolean
  onClick: () => void
}) {
  return (
    <Tool
      says={hidden ? "Show the side panel" : "Hide the side panel"}
      pressed={!hidden}
      className="relative"
      onClick={onClick}
    >
      <PanelRightIcon />
      {hidden && (
        <span
          data-marked={marked || undefined}
          className="absolute top-0.5 right-0.5 size-1.5 rounded-full bg-muted-foreground data-marked:bg-attention"
        />
      )}
    </Tool>
  )
}

/**
 * The Pane's own two doors in its header, in the new window (rows 97 and
 * 98): over the whole window, the sidebar and the card, and back
 * (`pane.zoom`, the window's zoom); in a window of its own and back
 * (`pane.pop-out`). Each runs its key's action on the Pane, given the
 * focus first (`menuOf`). A Pane away has none: its place in the card
 * says so and offers the way back.
 */
export function Doors({
  entry,
  zoomed,
  frame,
}: {
  entry: string
  zoomed: boolean
  frame: Frame
}) {
  const keyOf = useKeyLabel()
  const { run } = useMemo(() => menuOf(frame, entry), [frame, entry])
  return (
    <>
      <Tool
        says={keyOf(
          "pane.zoom",
          zoomed ? "Back in the card" : "Over the whole window"
        )}
        pressed={zoomed}
        onClick={() => run("pane.zoom")}
      >
        {zoomed ? <ShrinkIcon /> : <ExpandIcon />}
      </Tool>
      <Tool
        says="In a window of its own"
        pressed={false}
        onClick={() => run("pane.pop-out")}
      >
        <SquareArrowOutUpRightIcon />
      </Tool>
    </>
  )
}
