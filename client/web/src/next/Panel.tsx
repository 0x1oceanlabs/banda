/**
 * The side panel's buttons, in the card's head (#2742, row 38; ADR
 * 0188): + opens a Pane beside the Agent, ⤢ gives the panel the whole
 * card and back, ◨ hides the panel and shows it. They keep nothing: a
 * pick is the Pane's own open into the Group (`handleOf`), and a side
 * whole is the engine's own fact of its column (`cardOf`). A click
 * leaves the focus in the tile, as a tab's does.
 */
import { usePaneOn, useReach } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { paneHost } from "@banda/ui/pane"
import {
  Maximize2Icon,
  Minimize2Icon,
  PanelRightIcon,
  PlusIcon,
} from "lucide-react"
import type { MouseEvent } from "react"
import { choicesOf, firstOf } from "../launcher"
import { KINDS } from "../registry"
import type { Entry } from "../tiling/model"
import { type Frame, handleOf } from "../tiling/PaneFrame"

const stay = (event: MouseEvent) => event.preventDefault()

/** +: a menu of the Panes a Person can start, but a new Task, which is
 * New's; the list New's start offers as "or open" (`choicesOf`). What
 * is picked opens as `from` opens a Pane of its own: into its Group, on
 * its Project's machine. */
export function Opens({
  modules,
  from,
  frame,
}: {
  modules: readonly string[]
  from: Entry
  frame: Frame
}) {
  const { host } = useReach(from.project, paneHost(from.pane))
  const paneOn = usePaneOn()
  const first = firstOf(KINDS)?.kind
  const choices = choicesOf(KINDS, modules).filter(
    (one) => one.pane.kind !== first
  )
  if (choices.length === 0) return null
  const { open } = handleOf(
    frame,
    from.id,
    from.project,
    from.pane.kind,
    host ?? undefined,
    paneOn
  )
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
        {choices.map(({ pane, kind }) => {
          const Icon = kind.icon
          return (
            <DropdownMenuItem
              key={pane.kind}
              onClick={() => open(pane, "group")}
            >
              <Icon />
              {kind.title(pane.args)}
            </DropdownMenuItem>
          )
        })}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** ⤢: the side panel over the whole card, and back beside the Agent. */
export function Whole({ on, onClick }: { on: boolean; onClick: () => void }) {
  const says = on ? "Back beside the Agent" : "The side panel over the card"
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      aria-label={says}
      aria-pressed={on}
      title={says}
      className="shrink-0 text-muted-foreground"
      onMouseDown={stay}
      onClick={onClick}
    >
      {on ? <Minimize2Icon /> : <Maximize2Icon />}
    </Button>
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
  const says = hidden ? "Show the side panel" : "Hide the side panel"
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      aria-label={says}
      aria-pressed={!hidden}
      title={says}
      className="relative shrink-0 text-muted-foreground"
      onMouseDown={stay}
      onClick={onClick}
    >
      <PanelRightIcon />
      {hidden && (
        <span
          data-marked={marked || undefined}
          className="absolute top-0.5 right-0.5 size-1.5 rounded-full bg-muted-foreground data-marked:bg-attention"
        />
      )}
    </Button>
  )
}
