/**
 * The side panel's buttons, in the card's head (#2742, row 38; ADR
 * 0188): + opens a Pane beside the Agent, ⤢ gives the panel the whole
 * card and back, ◨ hides the panel and shows it. They keep nothing: a
 * pick is the frame's open into the Group, and a side whole is the
 * engine's own fact of its column (`cardOf`).
 */
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import type { PaneState } from "@banda/ui/pane"
import {
  Maximize2Icon,
  Minimize2Icon,
  PanelRightIcon,
  PlusIcon,
} from "lucide-react"
import { choicesOf, firstOf } from "../launcher"
import { KINDS } from "../registry"

/** +: a menu of the Panes a Person can start, but a new Task, which is
 * New's; the list New's start offers as "or open" (`choicesOf`). */
export function Opens({
  modules,
  onPick,
}: {
  modules: readonly string[]
  onPick: (pane: PaneState) => void
}) {
  const first = firstOf(KINDS)?.kind
  const choices = choicesOf(KINDS, modules).filter(
    (one) => one.pane.kind !== first
  )
  if (choices.length === 0) return null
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
            <DropdownMenuItem key={pane.kind} onClick={() => onPick(pane)}>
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
  const key = useKeyLabel()("column.maximize")
  const says = on ? "Back beside the Agent" : "The side panel over the card"
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      aria-label={says}
      aria-pressed={on}
      title={key ? `${says} (${key})` : says}
      className="shrink-0 text-muted-foreground"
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
