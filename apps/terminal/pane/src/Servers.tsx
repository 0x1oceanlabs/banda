/**
 * The servers started in Banda, on the bar (ADR 0044, decision 5): the
 * widget `terminal.ports`, the first one's port, and how many more. A
 * click lists every Project's; a row opens its server in a browser Pane
 * in its Project, or with Ctrl or ⌘ in the Person's browser, and its
 * square stops it.
 *
 *   in    projects  the Projects, each heard on its own
 *         engine    the engine, for each Project's `terminal.ports`
 *                   stream: its servers while it lasts, put together in
 *                   the order they came (`arrived.ts`)
 *   draws nothing while no Project has a server; else ":5173 +2", and a
 *         click opens the list: each server's address, whether an Agent
 *         or a Terminal started it and its program, its Project's Sign,
 *         and a square that stops it
 *   runs  `browser.open` with the server's address in its Project, on a
 *         row; with Ctrl or ⌘, the Person's browser instead; the
 *         engine's `terminal.stop_server` in its Project, on the square
 *         or Delete or Backspace, and a toast says why one failed, but
 *         for one the engine refused
 */
import {
  type Engine,
  type ProjectId,
  type ProjectSummary,
  Refused,
} from "@banda/contract"
import type { Server } from "@banda/contract/terminal"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { toast } from "@banda/ui/components/sonner"
import { problem } from "@banda/ui/lib/words"
import { useRun } from "@banda/core/react"
import type { WidgetProps } from "@banda/ui/module"
import { GlobeIcon, SquareIcon } from "lucide-react"
import type { MouseEvent } from "react"
import { useCallback, useEffect, useState } from "react"
import { arrived, type Placed } from "./arrived"

/** The servers' widget, as the top of this file says. */
export function ServersWidget({ engine, projects }: WidgetProps) {
  const [placed, setPlaced] = useState<Placed[]>([])
  const heard = useCallback(
    (project: ProjectId, servers: readonly Server[]) =>
      setPlaced((before) => arrived(before, project, servers)),
    []
  )
  const listening = projects.map((project) => (
    <Listen
      key={project.id}
      engine={engine}
      project={project.id}
      heard={heard}
    />
  ))
  // The listeners stand first, whatever follows, so none starts again.
  return (
    <>
      {listening}
      {placed.length > 0 && (
        <List placed={placed} projects={projects} engine={engine} />
      )}
    </>
  )
}

function List({
  placed,
  projects,
  engine,
}: {
  placed: readonly Placed[]
  projects: readonly ProjectSummary[]
  engine: Engine
}) {
  const first = placed[0]!
  const words = placed.map(({ server }) => address(server.port)).join(" · ")
  const named = new Map(projects.map((project) => [project.id, project]))
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <button
            type="button"
            aria-label={`Servers: ${words}`}
            title={words}
            className="flex h-6 items-center gap-1 rounded-control px-2 text-meta text-muted-foreground tabular-nums outline-none hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 data-popup-open:bg-muted data-popup-open:text-foreground"
          />
        }
      >
        <span>:{first.server.port}</span>
        {placed.length > 1 && (
          <span className="opacity-70">+{placed.length - 1}</span>
        )}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-80">
        <DropdownMenuGroup>
          <DropdownMenuLabel>Servers</DropdownMenuLabel>
          {placed.map((each) => (
            <Row
              key={`${each.project}/${each.server.port}`}
              placed={each}
              project={named.get(each.project)}
              engine={engine}
            />
          ))}
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function Row({
  placed: { project, server },
  project: named,
  engine,
}: {
  placed: Placed
  project: ProjectSummary | undefined
  engine: Engine
}) {
  const run = useRun()
  const url = `http://${address(server.port)}`
  const open = (event: MouseEvent) => {
    if (event.ctrlKey || event.metaKey)
      globalThis.open(url, "_blank", "noopener")
    else run("browser.open", { address: url, project })
  }
  // One that ended meanwhile is gone at the next look; a Stop not sent,
  // as its machine is away, says so (ADR 0106, law 4).
  const stop = () =>
    void engine
      .call(
        "terminal.stop_server",
        { port: server.port, process: server.process },
        { project }
      )
      .catch((error: unknown) => {
        if (error instanceof Refused) return
        toast.error(problem(error, `Stop ${address(server.port)}`))
      })
  const by = server.by === "agent" ? "Agent" : "Terminal"
  return (
    <DropdownMenuItem
      className="py-1.5"
      title="Opens in a browser Pane; Ctrl-click or ⌘-click opens it in your browser. Delete stops it."
      onClick={open}
      onKeyDown={(event) => {
        if (event.key === "Delete" || event.key === "Backspace") stop()
      }}
    >
      <GlobeIcon className="text-muted-foreground" />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="font-medium">{address(server.port)}</span>
        <span className="truncate text-meta text-muted-foreground">
          {server.program ? `${by} · ${server.program}` : by}
        </span>
      </span>
      {named && <ProjectSign project={named} />}
      <button
        type="button"
        aria-label={`Stop ${address(server.port)}`}
        title="Stop server"
        tabIndex={-1}
        className="flex size-6 items-center justify-center rounded-control opacity-0 group-hover/dropdown-menu-item:opacity-100 group-focus/dropdown-menu-item:opacity-100 hover:bg-destructive/10"
        onClick={(event) => {
          // The row opens what its square stops.
          event.stopPropagation()
          stop()
        }}
      >
        {/* A focused menu row sets the colour of everything inside it, the
            square inside the icon too, so fill and stroke name red themselves. */}
        <SquareIcon className="size-2.5 fill-destructive stroke-destructive" />
      </button>
    </DropdownMenuItem>
  )
}

function address(port: number): string {
  return `localhost:${port}`
}

/** Hears `project`'s servers while it is open; a Project that closes, or
 * whose stream ended, has none. */
function Listen({
  engine,
  project,
  heard,
}: {
  engine: Engine
  project: ProjectId
  heard: (project: ProjectId, servers: readonly Server[]) => void
}) {
  useEffect(() => {
    const stop = engine.stream(
      project,
      "terminal.ports",
      {},
      ({ servers }) => heard(project, servers),
      () => heard(project, [])
    )
    return () => {
      stop()
      heard(project, [])
    }
  }, [engine, project, heard])
  return null
}
