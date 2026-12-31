/**
 * The Tasks and the Projects as the Banda menu finds them (ADR 0017; ADR
 * 0022, decision 4). The Tasks are the sidebar's lists, which any App's
 * Watch fills, and they open, open beside and go to Later as there.
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { OwnWindow } from "@banda/core"
import { useHere, useShownOf } from "@banda/core/react"
import { MARK_WORDS, ThreadMark } from "@banda/ui/components/banda-mark"
import { MachineMark } from "@banda/ui/components/machine-icon"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { seenNamed } from "@banda/ui/hooks/use-status"
import type { Key } from "@banda/ui/lib/keys"
import { folderGone } from "@banda/ui/lib/projects"
import type { FindProps, MenuAct, MenuRow, Source } from "@banda/ui/module"
import type { Listed, Lists } from "@banda/ui/pane"
import { calls, lookOf, standOf } from "@banda/ui/status"
import { useLayoutEffect, useMemo } from "react"
import { useLaterClock, useLists } from "../calls/stores"
import { LOCATE, locateRoute } from "../menu"
import { useMenuProjects } from "../titles/ThreadMenu"
import { offeredOf } from "./items"

const OPEN: Key = { code: "Enter" }
const BESIDE: Key = { code: "Enter", shift: true }

/** How many Tasks an empty menu offers. */
const RECENT = 6

/** What a Task's row is said by, besides what lists it. */
export type TasksAt = {
  /** The Project gone into: its Tasks alone, which leave out its name. */
  entered?: ProjectId
  /** A word is typed. */
  typed: boolean
  /** The menu shows the Tasks alone, under no heading. */
  alone?: boolean
  projects: readonly ProjectSummary[]
  /** The clock a Task's Later is read by (ADR 0074). */
  now: number
  /** Shift+Enter opens a Task in a window of its own, in place of beside:
   * the new window, on the desktop (#4263). */
  windows?: OwnWindow
}

/** The Tasks `lists` holds: what changed last first, as the sidebar has
 * them, in a Project and before a word is typed; found by words, as their
 * Apps list them. */
export function taskRows(lists: Lists, at: TasksAt): MenuRow[] {
  const { entered, typed, now } = at
  const listed = entered
    ? [[entered, lists[entered] ?? []] as const]
    : (Object.entries(lists) as [ProjectId, readonly Listed[]][])
  const all = listed.flatMap(([project, tasks]) =>
    tasks.map((task) => ({ project, task }))
  )
  const rootEmpty = !entered && !typed
  if (entered || rootEmpty) {
    const turn = (task: Listed) => Number(standOf(task, now) === "turn")
    all.sort(
      (a, b) => turn(b.task) - turn(a.task) || b.task.changed - a.task.changed
    )
  }
  return all.map(({ project, task }, place) => ({
    ...taskRow(project, task, at),
    ...(rootEmpty && !at.alone && place < RECENT && RECENTLY),
    acts: () => taskActs(project, task, at),
  }))
}

const RECENTLY = { usual: true, heading: "Recent Tasks" } as const

function taskRow(project: ProjectId, task: Listed, at: TasksAt): MenuRow {
  return {
    id: `thread:${project}:${task.id}`,
    title: task.title,
    words: [task.said ?? "", task.calls ?? ""],
    icon: <TaskSign task={task} now={at.now} />,
    aside: <TaskAside task={task} project={project} at={at} />,
    // A pick goes as the sidebar's does.
    run: (window) => window.run("pane.pick", { project, pane: task.pane }),
  }
}

function taskActs(project: ProjectId, task: Listed, at: TasksAt): MenuAct[] {
  const { projects, now, windows } = at
  const args = { project, pane: task.pane }
  const known = projects.find((one) => one.id === project)
  return [
    {
      title: "Open",
      key: OPEN,
      run: (window) => window.run("pane.pick", args),
    },
    {
      title: windows ? `Open in a new ${windows}` : "Open beside",
      key: BESIDE,
      run: (window) =>
        window.run(windows ? "pane.pop-out" : "pane.beside", args),
    },
    // Its App's item actions and the sidebar list's (ADR 0087, decision
    // 12), each run by its id.
    ...offeredOf(task, { project: known, now }, "menu").map(
      ({ action, row }): MenuAct => ({
        title: row.title,
        run: (window) => window.run(action.id, { project, item: task.id }),
      })
    ),
  ]
}

function TaskSign({ task, now }: { task: Listed; now: number }) {
  const { look, doing } = lookOf(task, now)
  return <ThreadMark listed={task} look={look} doing={doing} />
}

/** Its Project, and what it waits for. Another machine's names that
 * machine between them (ADR 0095, decision 8): "banda ▭ arc · waits", as
 * the Window marked what that machine lists. */
function TaskAside({
  task,
  project,
  at,
}: {
  task: Listed
  project: ProjectId
  at: TasksAt
}) {
  const { host } = task
  const shown = useShownOf(host)
  const there =
    host === undefined ? undefined : (shown?.named ?? seenNamed(host))
  const listing = host === undefined ? at.projects : shown?.projects
  const name = at.entered
    ? undefined
    : listing?.find((one) => one.id === project)?.name
  const { look } = lookOf(task, at.now)
  const waiting = (calls(look) || look === "woke") && MARK_WORDS[look]
  if (!there) return [name, waiting].filter(Boolean).join(" · ")
  return (
    <span className="flex items-center gap-1">
      {name && <span>{name}</span>}
      <MachineMark named={there} form="compact" />
      {waiting && <span>· {waiting}</span>}
    </span>
  )
}

/** The Projects the menu offers: no scratch one. */
export const offeredProjects = (projects: readonly ProjectSummary[]) =>
  projects.filter((one) => !one.scratch)

function useOffered(): readonly ProjectSummary[] {
  const projects = useMenuProjects()
  return useMemo(() => offeredProjects(projects), [projects])
}

export const tasksSource: Source = {
  id: "window.tasks",
  label: "Tasks",
  sift: 8,
  Find: function FindTasks({ words, at, found }: FindProps) {
    const lists = useLists()
    const now = useLaterClock()
    const projects = useOffered()
    const windows = useHere((here) => here.windows)
    const typed = words !== ""
    const entered = at.entered ? at.project : undefined
    const alone = at.only !== undefined
    const rows = useMemo(
      () => taskRows(lists, { entered, typed, alone, projects, now, windows }),
      [lists, entered, typed, alone, projects, now, windows]
    )
    useLayoutEffect(() => found(rows), [found, rows])
    return null
  },
}

/** A Project gone into: every source looks in it. */
const insideOf = (project: ProjectSummary): Source => ({
  id: `project:${project.id}`,
  label: project.name,
  project: project.id,
  Find: () => null,
})

export const projectRows = (projects: readonly ProjectSummary[]): MenuRow[] =>
  projects.map((project) => {
    const row = {
      title: project.name,
      icon: <ProjectSign project={project} />,
      inside: insideOf(project),
    }
    // One whose folder is missing finds it first (ADR 0026).
    if (folderGone(project))
      return {
        ...row,
        id: locateRoute(project.id),
        aside: `Folder missing · ${LOCATE}`,
      }
    return {
      ...row,
      id: `project:${project.id}`,
      acts: [
        { title: "Open", key: OPEN, inside: row.inside },
        {
          title: "New Task here",
          run: (window) => window.run("new.task@1", { project: project.id }),
        },
      ],
    }
  })

export const projectsSource: Source = {
  id: "window.projects",
  label: "Projects",
  sift: 5,
  // By its name or ID.
  route: (route, projects) => {
    const named = /^project\.(?:locate\.)?(.+)$/.exec(route)?.[1].toLowerCase()
    const project = projects.find(
      (one) => one.id === named || one.name.toLowerCase() === named
    )
    return project && insideOf(project)
  },
  Find: function FindProjects({ at, found }: FindProps) {
    const projects = useOffered()
    const rows = useMemo(
      () => (at.entered ? NONE : projectRows(projects)),
      [at.entered, projects]
    )
    useLayoutEffect(() => found(rows), [found, rows])
    return null
  },
}

const NONE: readonly MenuRow[] = []
