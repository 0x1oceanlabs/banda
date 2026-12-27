/**
 * A machine's Tasks, as the frame's list shows them: each Project's list
 * as `agents.tasks` gives it, with each row its engine says whole put in
 * place (P4-5, `heardRow`), or read again as that Project's Agents say a
 * fact a list shows where its engine says no rows. The frame works out
 * nothing of a Task and keeps no model of one: a row is the contract's
 * `ListedThread`.
 */
import {
  type Engine,
  type Event,
  type EventFilter,
  type ProjectId,
  type ProjectSummary,
  Refused,
  type Status,
} from "@banda/contract"
import type { Look } from "@banda/contract/look"
import {
  heardRow,
  LIST_KINDS,
  type ListedThread,
  type ThreadList,
} from "@banda/contract/agents"
import {
  type KeptHosts,
  machineLook,
  type Readable,
  sameEach,
  type Shown,
} from "@banda/core"

import { machineLabels, startSaid } from "./words"

/** A Task in the list, with the machine it is on, by its key among the
 * phone's hosts, and the Project it is in; `in` is empty for a Task with
 * no Project, whose own Project has no name. */
export type Row = {
  machine: string
  project: ProjectId
  in: string
  task: ListedThread
}

const latest = (a: Row, b: Row) => b.task.updated_at - a.task.updated_at

/** A Project a Task can start in, by its name. */
export type Named = { id: ProjectId; name: string; none?: true }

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
 * that only dropped reads nothing anew. The rows are of machine `on`.
 * `told` hears the whole list and the Projects it is of, the
 * latest first, at each change; `failed` why a read did not answer.
 * Returns how to stop.
 */
export function followTasks(
  engine: Engine,
  on: string,
  told: (rows: Row[], projects: Named[], complete: boolean) => void,
  failed: (why: string) => void
): () => void {
  let over = false
  /** The Projects shown, by name, once their list was read. */
  let names = new Map<ProjectId, string>()
  const lists = new Map<ProjectId, ThreadList>()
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
            tasks.tasks
              .filter((task) => !task.archived)
              .map((task) => ({
                machine: on,
                project,
                in: names.get(project) ?? "",
                task,
              }))
          )
          .sort(latest),
        // A Task's own Project has no name, and is none to start one in:
        // one with no Project starts in the machine's own ID, which the
        // page makes a Project of its own for (#4452).
        [
          ...[...names].flatMap(([id, name]) => (name ? [{ id, name }] : [])),
          ...(machine
            ? [{ id: machine, name: startSaid.none, none: true as const }]
            : []),
        ],
        lists.size === names.size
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
      lists.set(project, list)
      tell()
      if (!stops.has(project))
        stops.set(
          project,
          engine.follow(
            project,
            list.at,
            TASKS,
            (event) => heard(project, event),
            (refusal) => {
              stops.delete(project)
              // Ended with no refusal, the list is to be read again.
              if (!refusal && !over) void tasks(project)
            },
            { view: true }
          )
        )
    })

  /** `project`'s list with `task`'s row as `put` says it: in place of
   * the one held, or none where the engine has none. */
  const putRow = (project: ProjectId, task: string, put?: ListedThread) => {
    const list = lists.get(project)
    if (!list) return
    const others = list.tasks.filter((one) => one.id !== task)
    lists.set(project, { ...list, tasks: put ? [put, ...others] : others })
    tell()
  }

  /** `putRow` for a fact heard: a read of the list or of that row on its
   * way began before it, so it runs once more, and its answer leaves no
   * older row. */
  const heardPut = (project: ProjectId, task: string, put?: ListedThread) => {
    for (const key of [project, `${project} ${task}`])
      if (reading.has(key)) reading.set(key, true)
    putRow(project, task, put)
  }

  /** Reads `task`'s row as `project`'s list has it. */
  const row = (project: ProjectId, task: string): Promise<void> =>
    once(`${project} ${task}`, async () => {
      const read = await engine.call("agents.tasks", { task }, { project })
      if (over || !names.has(project)) return
      putRow(
        project,
        task,
        read.tasks.find((one) => one.id === task)
      )
    })

  /** What the list does with `event`: from an engine that says each row
   * whole (P4-5), it puts that row in place, reads one row where only the
   * reader's read says it, or drops one; from one before, it reads the
   * list again. */
  const heard = (project: ProjectId, event: Event) => {
    const list = lists.get(project)
    const said = list?.rows ? heardRow(list, event) : "whole"
    if (said === undefined) return
    if (said === "whole") return void tasks(project)
    if ("read" in said) return void row(project, said.read)
    // It folds no mark: the row says the reader's own.
    if ("mark" in said) return void row(project, said.mark)
    if ("drop" in said) return heardPut(project, said.drop)
    heardPut(project, said.row.id, said.row)
  }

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
          },
          { view: true }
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
  look?: Look
  key: string
  name: string
  status: Status
  asOf?: number
  projects: Named[]
  failed?: string
}

/** The one list of every machine: the rows, the latest first, none
 * until a machine's list was read; and the machines, in the hosts'
 * order. */
export type Listed = {
  rows?: Row[]
  machines: Reached[]
  /** A push names no machine. Its destination is unambiguous only
   * after every machine has reported its Projects and their Tasks. */
  complete?: boolean
}

/** The hosts as the list follows them. */
export type ListHost = Pick<Shown, "name" | "named" | "asOf">
type Followed = Readable<readonly ListHost[]> & Pick<KeptHosts, "engine">

/**
 * Follows the Tasks of every machine among `hosts`, each on its own
 * engine (`followTasks`), as machines come and go, and tells them as one
 * list. A machine gone from the hosts is followed no more and its rows
 * go; its engine is the hosts' to end. Returns how to stop, which closes
 * the engines followed.
 */
export function followMachines(
  hosts: Followed,
  told: (now: Listed) => void,
  listen?: (name: string, engine: Engine) => (() => void) | undefined
): () => void {
  type One = {
    engine: Engine
    look?: Look
    rows?: Row[]
    complete?: boolean
    projects: Named[]
    failed?: string
    stop: () => void
  }
  const at = new Map<string, One>()
  let labels = new Map<string, string>()
  let lists: Row[][] = []
  let ordered: Row[] | undefined
  let over = false
  const tell = () => {
    if (over) return
    const read = [...at.values()].flatMap(({ rows, engine }) =>
      rows && engine.status.state !== "refused" ? [rows] : []
    )
    // A name or link changed. Only merge the lists if the rows changed.
    if (!sameEach(lists, read)) {
      lists = read
      ordered = read.length > 1 ? read.flat().sort(latest) : read[0]
    }
    told({
      complete: [...at.values()].every(
        (one) => one.complete && one.engine.status.state !== "refused"
      ),
      ...(ordered && { rows: ordered }),
      machines: hosts.get().flatMap(({ name, named, asOf }) => {
        const one = at.get(name)
        return one
          ? [
              {
                key: name,
                ...(one.look &&
                  one.engine.status.state !== "refused" && {
                    look: one.look,
                  }),
                name: labels.get(name) ?? named.name,
                status:
                  one.engine.stale && one.engine.status.state !== "refused"
                    ? { state: "away" as const }
                    : one.engine.status,
                ...(asOf !== undefined && { asOf }),
                projects:
                  one.engine.status.state === "refused" ? [] : one.projects,
                ...(one.failed !== undefined && { failed: one.failed }),
              },
            ]
          : []
      }),
    })
  }
  const take = () => {
    const current = hosts.get()
    labels = machineLabels(current)
    const names = new Set(current.map(({ name }) => name))
    for (const [name, one] of at)
      if (!names.has(name)) {
        one.stop()
        at.delete(name)
      }
    for (const name of names) {
      const engine = hosts.engine(name)
      const before = at.get(name)
      if (before?.engine === engine) continue
      // KeptHosts replaces a refused engine when the host returns.
      before?.stop()
      const one: One = {
        engine,
        projects: [],
        stop: () => undefined,
      }
      at.set(name, one)
      // Like its rows, a machine's look stays current while the Person
      // reads another screen. The stream gives the current revision first.
      const unpaint = machineLook(engine).listen((look) => {
        if (over || at.get(name) !== one) return
        one.look = look
        tell()
      })
      const unwatch = engine.watch(tell)
      const stop = followTasks(
        engine,
        name,
        (rows, projects, complete) => {
          one.rows = rows
          one.projects = projects
          one.complete = complete
          delete one.failed
          tell()
        },
        (why) => {
          one.failed = why
          tell()
        }
      )
      const detach = listen?.(name, engine)
      one.stop = () => {
        unpaint?.()
        detach?.()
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
