/**
 * An Arc's own sections in its details (#3889; #2742, row 67): the
 * Projects it hears, and what its session cost so far and how full its
 * context is. What it spent today, and how often it was woken, no engine
 * says, so neither is here.
 */
import { useMemo } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Usage } from "@banda/contract/agents"
import { useMachines } from "@banda/core/react"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { DetailsSection } from "@banda/ui/components/thread-details"
import { useRead } from "@banda/ui/hooks/use-read"
import { contextWords, costWords } from "../composer/usage"
import { heardBy } from "./arc-words"

const ROW = "flex min-h-7 min-w-0 items-center gap-2 px-2 text-ui"

/** What Arc `thread` hears: every Project, or those it names. Its engine
 * says, as the details open. */
export function Hears({
  engine,
  project,
  thread,
}: {
  engine: Engine
  project: ProjectId
  thread: string
}) {
  const read = useRead(
    useMemo(
      () => () => engine.call("agents.arcs", {}, { project }),
      [engine, project]
    )
  )
  const machines = useMachines()
  const heard = read.state === "ready" ? heardBy(read.value, thread) : undefined
  if (heard === undefined) return null
  if (heard === null) return <DetailsSection name="Hears" sum="Every Project" />
  const known = new Map(
    machines?.flatMap(({ projects }) =>
      projects.map((one) => [one.id, one] as const)
    )
  )
  // One this window does not list, as on a machine it does not know, has
  // no name here: the sum counts it all the same.
  const named = heard.flatMap((id) => known.get(id) ?? [])
  if (heard.length === 1 && named[0])
    return (
      <DetailsSection
        name="Hears"
        sum={
          <>
            <ProjectSign project={named[0]} size={14} />
            {named[0].name}
          </>
        }
      />
    )
  return (
    <DetailsSection
      name="Hears"
      sum={`${heard.length} ${heard.length === 1 ? "Project" : "Projects"}`}
    >
      {named.length > 0 && (
        <ul>
          {named.map((one) => (
            <li key={one.id} className={ROW}>
              <ProjectSign project={one} size={14} />
              <span className="min-w-0 truncate">{one.name}</span>
            </li>
          ))}
        </ul>
      )}
    </DetailsSection>
  )
}

/** What the Arc's session used so far: its cost, where its Harness says
 * it, and its context. */
export const Spent = ({ usage }: { usage: Usage }) => (
  <DetailsSection
    name="Spent"
    sum={usage.cost && `${costWords(usage.cost)} this session`}
  >
    <p className={ROW}>{contextWords(usage)}</p>
  </DetailsSection>
)
