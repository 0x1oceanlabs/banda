/**
 * + after a card's tabs (#2742, row 38): the new window's card and a
 * Task's own window both draw it (#4425), so it is one of the card's
 * parts both take. It keeps nothing: a pick is the Pane's own open into
 * the Group (`handleOf`). First come what the Task's own App opens beside
 * it, as its side chat, by its item actions (`Stand.beside`). It ends with what the Task closed last, while
 * the engine keeps one (row 56): the line runs the action its key runs
 * (`pane.reopen`).
 */
import type { Closed } from "@banda/contract/workspaces"
import { HostsContext, unreached, usePaneOn, useReach } from "@banda/core/react"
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
import { paneHost } from "@banda/ui/pane"
import { PlusIcon, RotateCcwIcon, SquareMenuIcon } from "lucide-react"
import { memo, useContext } from "react"
import { othersOf } from "../launcher"
import { KINDS, nameOf } from "../registry"
import { paneOf } from "../tiling/card"
import type { Entry } from "../tiling/model"
import { type Frame, handleOf, useRunsFrom } from "../tiling/PaneFrame"

/** +: a menu of the Panes a Person can start, but a new Task, which is
 * New's; the list New's start offers as "or open" (`othersOf`). What
 * is picked opens as `from` opens a Pane of its own: into its Group, on
 * its Project's machine. What does not open there is dimmed, with why (ADR
 * 0106, decision 2), and every line while that machine is away, which the
 * Pane's own pill says. Its last line brings back the Pane the Task
 * `closed` last, by the name it had, with the key that does the same; or
 * what the card itself closed after it, which `reopens` names. */
export const Opens = memo(function Opens({
  modules,
  from,
  closed,
  reopens,
  details,
  frame,
}: {
  modules: readonly string[]
  from: Entry
  closed?: Closed
  reopens?: string
  /** Shows the Task details again, where their tab was closed and the
   * head has no button for them (#5716): the menu's first line. */
  details?: (() => void) | undefined
  frame: Frame
}) {
  const reach = useReach(from.project, paneHost(from.pane))
  const { host } = reach
  const { runs } = useRunsFrom(from, reach, frame.run)
  const paneOn = usePaneOn()
  const keyOf = useKeyLabel()
  const kept = useContext(HostsContext)
  const there = host ? kept.modulesOf(host) : undefined
  const choices = othersOf(KINDS, there ?? modules, runs)
  const away = unreached(reach)
  const was =
    reopens ?? (closed && nameOf(paneOf(closed), undefined, closed.named).title)
  if (choices.length === 0 && !was && !details) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Open beside the Agent"
            title="Open beside the Agent"
            className="shrink-0 text-muted-foreground"
          />
        }
      >
        <PlusIcon />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        {details && (
          <DropdownMenuItem onClick={details}>
            <SquareMenuIcon />
            Task details
          </DropdownMenuItem>
        )}
        <Beside from={from} away={away} frame={frame} />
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
              {why && <span className="ml-auto pl-4 text-meta">{why}</span>}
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
              <span className="max-w-72 min-w-0 truncate">Reopen {was}</span>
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

/** What the App of the Item `from` shows opens beside it, as the menu
 * opens: a Task's side chat. */
function Beside({
  from,
  away,
  frame,
}: {
  from: Entry
  away: boolean
  frame: Frame
}) {
  return frame.stand?.(from.id)?.beside.map(({ id, title, icon, args }) => {
    const Icon = icon
    return (
      <DropdownMenuItem
        key={id}
        disabled={away}
        onClick={() => frame.run(id, args)}
      >
        <Icon />
        {title}
      </DropdownMenuItem>
    )
  })
}
