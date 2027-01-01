import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import {
  type Engine,
  type ProjectId,
  type ProjectList,
  type ProjectSummary,
  Refused,
} from "@banda/contract"
import { useMachines } from "@banda/core/react"
import { onRestart } from "./use-file-url"
import { READ_AGAIN, type Source, useMachineLive } from "./use-live"
import type { Read } from "./use-read"
import { useMachine } from "./use-status"
import {
  openProjects,
  sameProjects,
  shownProjects,
} from "@banda/ui/lib/projects"

/** What a machine says as its Projects' list reads otherwise (ADR 0127):
 * the kernel's own fact, in that machine's log. */
const CHANGED = { module: "projects", kinds: ["changed"] }

const LOADING = { state: "loading" } as const

/** The list as `engine`'s machine says it, with its place in that
 * machine's log. An engine from before the fact refuses it as invalid, as
 * it has no such method: it has only its list, which names no place, and
 * says no change of it. Remove once no machine runs an engine from before
 * it. */
async function readList(engine: Engine): Promise<ProjectList> {
  try {
    return await engine.call("projects.listed", {})
  } catch (error) {
    if (!(error instanceof Refused) || error.refusal.code !== "invalid")
      throw error
    return { at: 0, projects: await engine.call("projects.list", {}) }
  }
}

/** The list of Projects a machine's engine said, and which machine. */
export type SaidProjects = ProjectList & { machine: ProjectId }

/** The list of `engine`'s machine as a view followed in its log: read
 * again on each fact of its Projects. A list that says what it said keeps
 * the one before, so what draws it is not drawn again. */
function listOf(engine: Engine, machine: ProjectId): Source<SaidProjects> {
  let was: ProjectSummary[] | undefined
  return {
    read: async () => {
      const list = await readList(engine)
      if (was && sameProjects(was, list.projects))
        return { ...list, machine, projects: was }
      was = list.projects
      return { ...list, machine }
    },
    filter: CHANGED,
    apply: () => READ_AGAIN,
  }
}

/** How many times `engine` started anew since this mounted: what an engine
 * finds as it starts, as a folder gone while it was stopped, no fact says. */
function useStarts(engine: Engine): number {
  const [starts, setStarts] = useState(0)
  useEffect(
    () => onRestart(engine, () => setStarts((count) => count + 1)),
    [engine]
  )
  return starts
}

/**
 * Every Project of `engine`'s machine, the archived too (ADR 0026). Read
 * once, then again each time that machine says one changed (ADR 0127): a
 * Project added, renamed or removed anywhere, as by `banda project add`,
 * shows as the machine says so, on this machine and on another alike. A
 * list that says what it said keeps the one before. `put` draws a Project
 * the engine just answered ahead of the list that says it; the next list
 * read wins. `said` is the list as the machine said it, with none put.
 */
export function useProjects(engine: Engine): {
  listed: Read<ProjectSummary[]>
  said: SaidProjects | undefined
  put: (project: ProjectSummary) => void
} {
  const machine = useMachine(engine)
  const source = useMemo(
    () => (machine ? listOf(engine, machine) : null),
    [engine, machine]
  )
  const live = useMachineLive(engine, source, useStarts(engine))
  const view = live.state === "ready" ? live.view : undefined
  // What was put, over the list it was put on alone.
  const [ahead, setAhead] = useState<{
    on: ProjectList
    projects: ProjectSummary[]
  }>()
  const put = useCallback(
    (project: ProjectSummary) => {
      if (!view) return
      setAhead((was) => ({
        on: view,
        projects: [
          ...(was?.on === view ? was.projects : []).filter(
            (one) => one.id !== project.id
          ),
          project,
        ],
      }))
    },
    [view]
  )
  const read = view?.projects
  const over = ahead?.on === view ? ahead?.projects : undefined
  const projects = useMemo(
    () =>
      read && over
        ? [
            ...read.filter((one) => !over.some((put) => put.id === one.id)),
            ...over,
          ]
        : read,
    [read, over]
  )
  const refusal = live.state === "refused" ? live.refusal : undefined
  const listed = useMemo<Read<ProjectSummary[]>>(() => {
    if (projects) return { state: "ready", value: projects }
    return refusal ? { state: "refused", refusal } : LOADING
  }, [projects, refusal])
  return { listed, said: view, put }
}

/** The Project of `engine`'s machine whose shell runs a line the settings
 * offer there: the first that can be opened; none before the list is read. */
export function useShellProject(engine: Engine): ProjectId | undefined {
  const { listed } = useProjects(engine)
  return listed.state === "ready"
    ? openProjects(shownProjects(listed.value))[0]?.id
    : undefined
}

/**
 * Calls `found` each time `engine`'s machine lists `project` as missing
 * no more: its folder located, or back where it was, as a disk mounted
 * after the engine started. It follows the list only while `waiting`, as
 * while a Pane of the Project is refused, so a Pane that is not follows
 * nothing more.
 */
export function useFound(
  engine: Engine,
  project: ProjectId,
  waiting: boolean,
  found: () => void
): void {
  const machine = useMachine(engine)
  const source = useMemo(
    () => (waiting && machine ? listOf(engine, machine) : null),
    [engine, machine, waiting]
  )
  const live = useMachineLive(engine, source, useStarts(engine))
  const missing =
    live.state === "ready"
      ? live.view.projects.find((one) => one.id === project)?.missing
      : undefined
  const was = useRef(missing)
  useEffect(() => {
    if (was.current === true && missing === false) found()
    if (missing !== undefined) was.current = missing
  }, [missing, found])
}

/** Whether there is no Project at all, as on a first run: then the window
 * lists nothing because there is nothing to list. So say its engine and
 * each other machine the window knows; one not heard yet may have some. */
export function useNoProjects(engine: Engine): boolean {
  const { listed } = useProjects(engine)
  const machines = useMachines() ?? []
  return (
    listed.state === "ready" &&
    listed.value.length === 0 &&
    machines.every(
      ({ machine, projects }) => machine !== undefined && projects.length === 0
    )
  )
}
