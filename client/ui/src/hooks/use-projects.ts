import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import {
  type Engine,
  type ProjectId,
  type ProjectList,
  type ProjectSummary,
  Refused,
} from "@banda/contract"
import { onRestart } from "./use-file-url"
import { READ_AGAIN, type Source, useMachineLive } from "./use-live"
import type { Read } from "./use-read"
import { sameOrder } from "@banda/ui/lib/order"
import { sameProjects } from "@banda/ui/lib/projects"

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

/** A machine's list, and the Projects `removed` from it: those one list
 * its engine gave here had, and a later one has no more. One no list had,
 * as one only `put`, is not among them. */
type Followed = ProjectList & { removed: readonly ProjectId[] }

const NONE: readonly ProjectId[] = []

/** The list of `engine`'s machine as a view followed in its log: read
 * again on each fact of its Projects. A list that says what it said keeps
 * the one before, so what draws it is not drawn again. */
function listOf(engine: Engine): Source<Followed> {
  let was: Followed | undefined
  let asked = 0
  let answered = 0
  return {
    read: async () => {
      const turn = ++asked
      const list = await readList(engine)
      // One answered after a later one says nothing: it is older.
      if (was && turn < answered) return was
      answered = turn
      const ids = new Set(list.projects.map((one) => one.id))
      const gone = was
        ? [...was.removed, ...was.projects.map((one) => one.id)].filter(
            (id) => !ids.has(id)
          )
        : NONE
      was = {
        at: list.at,
        projects:
          was && sameProjects(was.projects, list.projects)
            ? was.projects
            : list.projects,
        removed: was && sameOrder(was.removed, gone) ? was.removed : gone,
      }
      return was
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
 * read wins.
 */
export function useProjects(engine: Engine): {
  listed: Read<ProjectSummary[]>
  /** Those that went from the list while this followed it, the same while
   * none does. */
  removed: readonly ProjectId[]
  put: (project: ProjectSummary) => void
} {
  const source = useMemo(() => listOf(engine), [engine])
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
  return { listed, removed: view?.removed ?? NONE, put }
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
  const source = useMemo(
    () => (waiting ? listOf(engine) : null),
    [engine, waiting]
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
