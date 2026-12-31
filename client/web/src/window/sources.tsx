/**
 * The Tasks and the Projects as the Banda menu finds them (ADR 0017; ADR
 * 0022, decision 4). The Tasks are the sidebar's lists, which any App's
 * Watch fills, and they open, open beside and go to Later as there.
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { OwnWindow } from "@banda/core"
import { useHere, useShownOf } from "@banda/core/react"
import {
  callColor,
  COLOR_CLASS,
  ThreadMark,
} from "@banda/ui/components/banda-mark"
import { MachineMark } from "@banda/ui/components/machine-icon"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { seenNamed } from "@banda/ui/hooks/use-status"
import { useMinute } from "@banda/ui/hooks/use-now"
import type { Key } from "@banda/ui/lib/keys"
import { folderGone } from "@banda/ui/lib/projects"
import type { FindProps, MenuAct, MenuRow, Source } from "@banda/ui/module"
import type { Listed, Lists } from "@banda/ui/pane"
import { callWordOf } from "@banda/ui/lib/stand-words"
import { atOf, lookOf, standOf, wokeAt } from "@banda/ui/status"
import { short } from "@banda/ui/lib/words"
import {
  ArrowRightIcon,
  Columns2Icon,
  ExternalLinkIcon,
  SquarePenIcon,
} from "lucide-react"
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
    ...(rootEmpty && place < RECENT && { usual: true }),
    acts: () => taskActs(project, task, at),
  }))
}

function taskRow(project: ProjectId, task: Listed, at: TasksAt): MenuRow {
  return {
    id: `thread:${project}:${task.id}`,
    title: task.title,
    words: [task.said ?? "", task.calls ?? ""],
    icon: <TaskSign task={task} now={at.now} />,
    // In a Project gone into, only one of another machine says where.
    detail:
      at.entered && task.host === undefined ? undefined : (
        <TaskWhere task={task} project={project} at={at} />
      ),
    aside: <TaskStand task={task} now={at.now} />,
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
      icon: <ArrowRightIcon />,
      run: (window) => window.run("pane.pick", args),
    },
    {
      title: windows ? `Open in a new ${windows}` : "Open beside",
      key: BESIDE,
      icon: windows ? <ExternalLinkIcon /> : <Columns2Icon />,
      run: (window) =>
        window.run(windows ? "pane.pop-out" : "pane.beside", args),
    },
    // Its App's item actions and the sidebar list's (ADR 0087, decision
    // 12), each run by its id.
    ...offeredOf(task, { project: known, now }, "menu").map(
      ({ action, row }): MenuAct => ({
        title: row.title,
        icon: <row.icon />,
        run: (window) => window.run(action.id, { project, item: task.id }),
      })
    ),
  ]
}

function TaskSign({ task, now }: { task: Listed; now: number }) {
  const { look, doing } = lookOf(task, now)
  return <ThreadMark listed={task} look={look} doing={doing} />
}

/** How it stands, where it calls the Person or has woken, and since when:
 * a Question in the colour that asks, a failure in its own. */
function TaskStand({ task, now }: { task: Listed; now: number }) {
  // The Later clock moves only as one wakes; an age is by the minute.
  const minute = useMinute()
  const color = callColor(lookOf(task, now).look)
  const loud = color === "attention" || color === "destructive"
  const stand = standOf(task, now)
  // One put off counts to when it comes back, which is no age.
  const since =
    stand === "later"
      ? task.changed
      : atOf({ listed: task, stand, woke: wokeAt(task, now) })
  return (
    <span className={loud ? COLOR_CLASS[color] : undefined}>
      {[callWordOf(task, now), short(since, minute)]
        .filter(Boolean)
        .join(" · ")}
    </span>
  )
}

/** Its Project; another machine's names that machine after it (ADR 0095,
 * decision 8): "banda ▭ arc". */
function TaskWhere({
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
  if (!there) return name
  return (
    <span className="flex items-center gap-2">
      {name && <span className="truncate">{name}</span>}
      <MachineMark named={there} form="compact" />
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
  kind: "Task",
  usualLabel: "Recent Tasks",
  sift: 8,
  Find: function FindTasks({ words, at, found }: FindProps) {
    const lists = useLists()
    const now = useLaterClock()
    const projects = useOffered()
    const windows = useHere((here) => here.windows)
    const typed = words !== ""
    const entered = at.entered ? at.project : undefined
    const rows = useMemo(
      () => taskRows(lists, { entered, typed, projects, now, windows }),
      [lists, entered, typed, projects, now, windows]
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
      icon: <ProjectSign project={project} size={20} />,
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
        {
          title: "Open",
          key: OPEN,
          icon: <ArrowRightIcon />,
          inside: row.inside,
        },
        {
          title: "New Task here",
          icon: <SquarePenIcon />,
          run: (window) => window.run("new.task@1", { project: project.id }),
        },
      ],
    }
  })

export const projectsSource: Source = {
  id: "window.projects",
  label: "Projects",
  kind: "Project",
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
