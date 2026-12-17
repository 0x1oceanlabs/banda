/**
 * An Arc's own sections in its details (#3889; #2742, row 67): the
 * Projects it hears, and what its session cost so far and how full its
 * context is. What it spent today, and how often it was woken, no engine
 * says, so neither is here.
 */
import { useMemo } from "react"
import type { Engine, ProjectId, ProjectSummary } from "@banda/contract"
import type { ArcOf, Usage } from "@banda/contract/agents"
import { useMachines } from "@banda/core/react"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { DetailsSection } from "@banda/ui/components/thread-details"
import { READ_AGAIN, type Source, useLive } from "@banda/ui/hooks/use-live"
import { cn } from "@banda/ui/lib/utils"
import { contextWords, costWords, shareOf } from "../composer/usage"
import { heardBy } from "./arc-words"

const ROW = "flex min-h-7 min-w-0 items-center gap-2 px-2 text-ui"

/** What Arc `thread` hears: every Project, or those it names, as its
 * engine says now. */
export function Hears({
  engine,
  project,
  thread,
}: {
  engine: Engine
  project: ProjectId
  thread: string
}) {
  const source = useMemo<Source<{ at: number; arcs: ArcOf[] }>>(
    () => ({
      // `agents.arcs` names no place in the log: the one before it was read
      // misses nothing.
      read: async () => {
        const { at } = await engine.call(
          "agents.tasks",
          { task: thread },
          { project }
        )
        return { at, arcs: await engine.call("agents.arcs", {}, { project }) }
      },
      filter: {
        module: "agents",
        kinds: ["thread.kind", "thread.archived", "thread.unarchived"],
      },
      apply: () => READ_AGAIN,
    }),
    [engine, project, thread]
  )
  const live = useLive(engine, project, source)
  const machines = useMachines()
  const heard =
    live.state === "ready" ? heardBy(live.view.arcs, thread) : undefined
  if (heard === undefined) return null
  if (heard === null) return <DetailsSection name="Hears" sum="Every Project" />
  if (heard.length === 0)
    return <DetailsSection name="Hears" sum="Nothing, Project not trusted" />
  const known = new Map(
    machines?.flatMap(({ projects }) =>
      projects.map((one) => [one.id, one] as const)
    )
  )
  const named = heard.flatMap((id) => known.get(id) ?? [])
  // Those this window does not list, as one archived or on a machine it
  // does not know.
  const rest = heard.length - named.length
  if (named.length === 1 && rest === 0)
    return <DetailsSection name="Hears" sum={<Named project={named[0]!} />} />
  return (
    <DetailsSection
      name="Hears"
      sum={`${heard.length} ${heard.length === 1 ? "Project" : "Projects"}`}
    >
      <ul>
        {named.map((one) => (
          <li key={one.id} className={ROW}>
            <Named project={one} />
          </li>
        ))}
        {rest > 0 && (
          <li className={cn(ROW, "text-muted-foreground")}>
            {rest} not listed here
          </li>
        )}
      </ul>
    </DetailsSection>
  )
}

const Named = ({ project }: { project: ProjectSummary }) => (
  <>
    <ProjectSign project={project} size={14} />
    <span className="min-w-0 truncate">{project.name}</span>
  </>
)

/** What the Arc's session used so far: its cost, where its Harness says
 * it, and its context; nothing where it says neither. */
export function Spent({ usage }: { usage: Usage }) {
  const { cost, size } = usage
  if (!cost && size === 0) return null
  return (
    <DetailsSection
      name="Spent"
      sum={
        cost
          ? `${costWords(cost)} this session`
          : `${shareOf(usage)}% of the context`
      }
    >
      {size > 0 && <p className={ROW}>{contextWords(usage)}</p>}
    </DetailsSection>
  )
}
