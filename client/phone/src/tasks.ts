/**
 * A machine's Tasks, as the frame's list shows them: each Project's list
 * as `agents.tasks` gives it, read again as that Project's Agents say a
 * fact a list shows. The frame applies no fact itself and keeps no model
 * of a Task: a row is the contract's `ListedThread`.
 */
import {
  type Engine,
  type EventFilter,
  type ProjectId,
  type ProjectSummary,
  Refused,
} from "@banda/contract"
import { LIST_KINDS, type ListedThread } from "@banda/contract/agents"

import type { Status } from "@banda/contract"

import { startSaid } from "./words"

/** A Task in the list, with the machine it is on, by its key among the
 * phone's hosts, and the Project it is in; `in` is empty for a Task with
 * no Project, whose own Project has no name. */
export type Row = {
  machine: string
  project: ProjectId
  in: string
  task: ListedThread
}

/** A Project a Task can start in, by its name. */
export type Named = { id: ProjectId; name: string }

/**
 * The facts a list is read again for: the kinds every client's list
 * follows (`LIST_KINDS`), so a reply as it streams never crosses the link
 * for the list.
 */
export const TASKS = {
  module: "agents",
  kinds: LIST_KINDS,
} satisfies EventFilter

/** What a machine says as its Projects' list reads otherwise (ADR 0127). */
const CHANGED = { module: "projects", kinds: ["changed"] }

/** The Projects whose Tasks the list shows: none archived and none whose
 * folder is missing, as the window lists them (`rows` in
 * `client/core/src/hosts.ts`, `openProjects`), and each Task's own where
 * it has no Project. */
const shown = (projects: readonly ProjectSummary[]) =>
  projects.filter((project) => !project.archived && !project.missing)

/** How long a read that failed waits before it is asked again, as the
 * window's views wait (`use-live`). */
const AGAIN = 500

/**
 * Reads every Project's Tasks and follows them, by the rule the window's
 * views keep (`client/ui`'s `use-live`): read, follow from where the read
 * stood, read again when a subscription ends with no refusal, and ask a
 * read that failed again after a wait. The `Engine` returns a
 * subscription from where it stood as the link opens again, so a link
 * that only dropped reads nothing anew. The rows are of machine `on`. `told` hears the whole list and the Projects it is of, the
 * latest first, at each change; `failed` why a read did not answer.
 * Returns how to stop.
 */
export function followTasks(
  engine: Engine,
  on: string,
  told: (rows: Row[], projects: Named[]) => void,
  failed: (why: string) => void
): () => void {
  let over = false
  /** The Projects shown, by name, once their list was read. */
  let names = new Map<ProjectId, string>()
  const lists = new Map<ProjectId, ListedThread[]>()
  const stops = new Map<ProjectId, () => void>()
  /** What is being read, and whether it changed meanwhile: a Project's
   * Tasks by its ID, the Projects' list by `PROJECTS`. */
  const reading = new Map<string, boolean>()
  const waits = new Set<ReturnType<typeof setTimeout>>()
  let machine: ProjectId | undefined
  let stopProjects: (() => void) | undefined

  /** Tells the list once for all that changed in one turn: a link that
   * opens answers every Project at once. */
  let telling = false
  const tell = () => {
    if (telling) return
    telling = true
    queueMicrotask(() => {
      telling = false
      if (over) return
      told(
        [...lists]
          .flatMap(([project, tasks]) =>
            tasks
              .filter((task) => !task.archived)
              .map((task) => ({
                machine: on,
                project,
                in: names.get(project) ?? "",
                task,
              }))
          )
          .sort((a, b) => b.task.updated_at - a.task.updated_at),
        // A Task's own Project has no name, and is none to start one in:
        // one with no Project starts in the machine's own ID, which the
        // page makes a Project of its own for (#4452).
        [
          ...[...names].flatMap(([id, name]) => (name ? [{ id, name }] : [])),
          ...(machine ? [{ id: machine, name: startSaid.none }] : []),
        ]
      )
    })
  }

  /** Runs `read` for `key`, once more after it where it was asked again
   * meanwhile: a burst of facts is two reads, not one each. One that
   * failed is asked again after a wait, but one the machine refused. */
  const once = async (key: string, read: () => Promise<void>) => {
    if (reading.has(key)) {
      reading.set(key, true)
      return
    }
    reading.set(key, false)
    try {
      await read()
    } catch (error) {
      if (over) return
      failed(error instanceof Error ? error.message : String(error))
      if (error instanceof Refused) return
      const timer = setTimeout(() => {
        waits.delete(timer)
        void once(key, read)
      }, AGAIN)
      waits.add(timer)
    } finally {
      const again = reading.get(key)
      reading.delete(key)
      if (again && !over) void once(key, read)
    }
  }

  const drop = (project: ProjectId) => {
    stops.get(project)?.()
    stops.delete(project)
    lists.delete(project)
  }

  const tasks = (project: ProjectId): Promise<void> =>
    once(project, async () => {
      const list = await engine.call("agents.tasks", {}, { project })
      if (over || !names.has(project)) return
      lists.set(project, list.tasks)
      tell()
      if (!stops.has(project))
        stops.set(
          project,
          engine.follow(
            project,
            list.at,
            TASKS,
            () => void tasks(project),
            (refusal) => {
              stops.delete(project)
              // Ended with no refusal, the list is to be read again.
              if (!refusal && !over) void tasks(project)
            }
          )
        )
    })

  const projects = (): Promise<void> =>
    once(PROJECTS, async () => {
      const list = await engine.call("projects.listed", {})
      if (over) return
      names = new Map(shown(list.projects).map(({ id, name }) => [id, name]))
      for (const project of [...stops.keys(), ...lists.keys()])
        if (!names.has(project)) drop(project)
      tell()
      // One followed already is current by its subscription.
      for (const project of names.keys())
        if (!stops.has(project)) void tasks(project)
      // A machine with no log of its own says no fact (`at` is 0).
      if (!stopProjects && machine && list.at > 0)
        stopProjects = engine.follow(
          machine,
          list.at,
          CHANGED,
          () => void projects(),
          (refusal) => {
            stopProjects = undefined
            if (!refusal && !over) void projects()
          }
        )
    })

  const unwatch = engine.watch((status) => {
    if (status.state !== "open") return
    machine = status.machine
    // The first open reads. A later one reads only where nothing follows
    // the Projects, as on a machine that says no fact of them.
    if (!stopProjects) void projects()
  })

  return () => {
    over = true
    unwatch()
    stopProjects?.()
    for (const stop of stops.values()) stop()
    for (const timer of waits) clearTimeout(timer)
  }
}

const PROJECTS = "projects"

/** A machine the list is of: its key among the phone's hosts, the name
 * it says, its own link, the Projects a Task starts in there, and why
 * its list did not read. */
export type Reached = {
  key: string
  name: string
  status: Status
  projects: Named[]
  failed?: string
}

/** The one list of every machine: the rows, the latest first, none
 * until a machine's list was read; and the machines, in the hosts'
 * order. */
export type Listed = { rows?: Row[]; machines: Reached[] }

/** The hosts as the list follows them (`KeptHosts` of `client/core`). */
export type Followed = {
  get: () => readonly { name: string; named: { name: string } }[]
  subscribe: (listener: () => void) => () => void
  engine: (name: string) => Engine
}

/**
 * Follows the Tasks of every machine among `hosts`, each on its own
 * engine (`followTasks`), as machines come and go, and tells them as one
 * list. A machine gone from the hosts is followed no more and its rows
 * go; its engine is the hosts' to end. Returns how to stop, which closes
 * the engines followed.
 */
export function followMachines(
  hosts: Followed,
  told: (now: Listed) => void
): () => void {
  type One = {
    engine: Engine
    status: Status
    rows?: Row[]
    projects: Named[]
    failed?: string
    stop: () => void
  }
  const at = new Map<string, One>()
  let over = false
  const tell = () => {
    if (over) return
    const read = [...at.values()].flatMap(({ rows }) => (rows ? [rows] : []))
    told({
      ...(read.length > 0 && {
        rows: read.flat().sort((a, b) => b.task.updated_at - a.task.updated_at),
      }),
      machines: hosts.get().flatMap(({ name, named }) => {
        const one = at.get(name)
        return one
          ? [
              {
                key: name,
                name: named.name,
                status: one.status,
                projects: one.projects,
                ...(one.failed !== undefined && { failed: one.failed }),
              },
            ]
          : []
      }),
    })
  }
  const take = () => {
    const names = new Set(hosts.get().map(({ name }) => name))
    for (const [name, one] of at)
      if (!names.has(name)) {
        one.stop()
        at.delete(name)
      }
    for (const name of names) {
      if (at.has(name)) continue
      const engine = hosts.engine(name)
      const one: One = {
        engine,
        status: { state: "connecting" },
        projects: [],
        stop: () => undefined,
      }
      at.set(name, one)
      const unwatch = engine.watch((status) => {
        one.status = status
        tell()
      })
      const stop = followTasks(
        engine,
        name,
        (rows, projects) => {
          one.rows = rows
          one.projects = projects
          delete one.failed
          tell()
        },
        (why) => {
          one.failed = why
          tell()
        }
      )
      one.stop = () => {
        stop()
        unwatch()
      }
    }
    tell()
  }
  const unsubscribe = hosts.subscribe(take)
  take()
  return () => {
    over = true
    unsubscribe()
    for (const one of at.values()) {
      one.stop()
      one.engine.close()
    }
  }
}
