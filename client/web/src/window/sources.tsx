/**
 * The Tasks and the Projects as the Banda menu finds them (ADR 0017; ADR
 * 0022, decision 4). The Tasks are the sidebar's lists, which any App's
 * Watch fills, and they open, open beside and go to Later as there.
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { OwnWindow } from "@banda/core"
import { useHere, useShownOf } from "@banda/core/react"
import {
  BandaMark,
  callColor,
  COLOR_CLASS,
  MARK_WORDS,
  ThreadMark,
} from "@banda/ui/components/banda-mark"
import { MachineMark } from "@banda/ui/components/machine-icon"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { seenNamed } from "@banda/ui/hooks/use-status"
import { useHeldDoes } from "@banda/ui/hooks/use-held-does"
import { useMinute } from "@banda/ui/hooks/use-now"
import type { Key } from "@banda/ui/lib/keys"
import { folderGone } from "@banda/ui/lib/projects"
import type {
  FindProps,
  Led,
  MenuAct,
  MenuDoes,
  MenuRow,
  Source,
  WindowApi,
} from "@banda/ui/module"
import type { Listed, Lists } from "@banda/ui/pane"
import {
  callWordOf,
  subagentsSaid,
  worksWords,
} from "@banda/ui/lib/stand-words"
import { atOf, doesOf, lookOf, standOf, wokeAt } from "@banda/ui/status"
import { short } from "@banda/ui/lib/words"
import {
  ArrowRightIcon,
  Columns2Icon,
  ExternalLinkIcon,
  SquarePenIcon,
  Trash2Icon,
} from "lucide-react"
import { useLayoutEffect, useMemo } from "react"
import { useLaterClock, useLists } from "../calls/stores"
import { locateRoute } from "../menu"
import { leadsTo } from "../registry"
import { projectSays, useInbox } from "../sidebar"
import { useMenuProjects } from "../titles/ThreadMenu"
import { offeredOf } from "./items"

type Inbox = ReturnType<typeof useInbox>
type Row = Inbox["turn"][number]

const OPEN: Key = { code: "Enter" }
const BESIDE: Key = { code: "Enter", shift: true }

/** How many the empty menu says at most of what needs the Person, what
 * works and, with neither, what changed last. */
const MOST = { needs: 4, works: 3, recent: 3 }

/** What a Task's row is said by, besides what lists it. */
export type TasksAt = {
  /** The Project gone into: its Tasks alone, which leave out its name. */
  entered?: ProjectId
  projects: readonly ProjectSummary[]
  /** The clock a Task's Later is read by (ADR 0074). */
  now: number
  /** Shift+Enter opens a Task in a window of its own, in place of beside:
   * the new window, on the desktop (#4263). */
  windows?: OwnWindow
}

/** The Tasks `lists` holds: in a Project, all of its own, the Person's turn
 * first, then what changed last; for words, as their Apps list them. */
export function taskRows(lists: Lists, at: TasksAt): MenuRow[] {
  const { entered, now } = at
  const listed = entered
    ? [[entered, lists[entered] ?? []] as const]
    : (Object.entries(lists) as [ProjectId, readonly Listed[]][])
  const all = listed.flatMap(([project, tasks]) =>
    tasks.map((task) => ({ project, task }))
  )
  if (entered) {
    const turn = (task: Listed) => Number(standOf(task, now) === "turn")
    all.sort(
      (a, b) => turn(b.task) - turn(a.task) || b.task.changed - a.task.changed
    )
  }
  return all.map(({ project, task }) => taskRow(project, task, at))
}

/** The empty menu's Tasks, as the sidebar's Inbox has them: what calls the
 * Person, its Projects first, then what works, and no more than fit with a
 * first look at what comes under them: the sidebar has them all. With
 * neither there is room for what changed last, to go back to (ADR 0233,
 * decision 8). */
export function nowRows(
  { projects, turn, working, rest }: Inbox,
  at: TasksAt
): MenuRow[] {
  const done = ({ listed }: Row) => callWordOf(listed, at.now) === "Done"
  const calling = projects.slice(0, MOST.needs)
  // Where some are left out, one that is done goes before one that asks.
  const fit = new Set(
    [...turn.filter((row) => !done(row)), ...turn.filter(done)].slice(
      0,
      MOST.needs - calling.length
    )
  )
  const rowed = ({ project, listed }: Row) => taskRow(project.id, listed, at)
  const under = (heading: string, rows: readonly MenuRow[]) =>
    rows.map((row) => ({ ...row, heading, usual: true as const }))
  const now = [
    ...under("Needs you", [
      ...calling.map(callingRow),
      ...turn.filter((row) => fit.has(row)).map(rowed),
    ]),
    ...under(
      "Working",
      working.slice(0, MOST.works).map((row) => ({
        ...rowed(row),
        detail: <TaskDoes task={row.listed} />,
      }))
    ),
  ]
  return now.length > 0
    ? now
    : under(
        "Recent Tasks",
        rest
          .toSorted((a, b) => b.listed.changed - a.listed.changed)
          .slice(0, MOST.recent)
          .map(rowed)
      )
}

/** A Project that waits for the Person: Enter does its card's first act,
 * and Tab lists both (ADR 0098, decision 16). */
function callingRow(call: Inbox["projects"][number]): MenuRow {
  const { project, asks } = call
  const { title, acts } = projectSays(call)
  const first: MenuDoes =
    asks === "missing"
      ? { inside: insideOf(project) }
      : {
          run: (window) => window.run("file.outside", { file: project.folder }),
        }
  return {
    id: asks === "missing" ? locateRoute(project.id) : `project:${project.id}`,
    title,
    icon: (
      <BandaMark
        variant="agent"
        state="failed"
        playful={0}
        label={MARK_WORDS.failed}
        className="shrink-0"
      />
    ),
    detail: project.folder,
    aside: <span className={COLOR_CLASS.destructive}>Failed</span>,
    ...first,
    acts: [
      { title: acts[0], key: OPEN, icon: <ArrowRightIcon />, ...first },
      {
        title: acts[1],
        icon: <Trash2Icon />,
        run: (window) => window.run("projects.remove", { project: project.id }),
      },
    ],
  }
}

function taskRow(project: ProjectId, task: Listed, at: TasksAt): MenuRow {
  const led = ledFrom(project, task)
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
    // A pick goes as the sidebar's does; one that asks is answered here.
    ...(led && !led.beside
      ? { inside: led.inside }
      : {
          run: (window: WindowApi) =>
            window.run("pane.pick", { project, pane: task.pane }),
        }),
    acts: () => taskActs(project, task, at, led),
  }
}

/** Where it leads, as its App says; what is looked into there has it as it
 * stands meanwhile. */
function ledFrom(project: ProjectId, task: Listed): Led | undefined {
  const led = leadsTo(task, project)
  if (!led) return undefined
  const { Find } = led.inside
  const Live = (props: FindProps) => {
    const tasks = useLists()[project]
    const now = tasks?.find(({ id }) => id === task.id)
    return <Find {...props} of={now ?? task} />
  }
  return { ...led, inside: { ...led.inside, Find: Live } }
}

function taskActs(
  project: ProjectId,
  task: Listed,
  at: TasksAt,
  led?: Led
): MenuAct[] {
  const { projects, now, windows } = at
  const args = { project, pane: task.pane }
  const known = projects.find((one) => one.id === project)
  const first = led && !led.beside
  return [
    ...(first ? [{ ...led, key: OPEN }] : []),
    {
      title: "Open",
      key: first ? undefined : OPEN,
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
    ...(led?.beside ? [led] : []),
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

/** What its Agent does now, as its card says it. */
function TaskDoes({ task }: { task: Listed }) {
  const minute = useMinute()
  const does = useHeldDoes(useMemo(() => doesOf(task), [task]))
  return (
    does &&
    (subagentsSaid(does, task.subagents?.said) ?? worksWords(does, minute))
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
  sift: 8,
  Find: ({ words, at, found }: FindProps) =>
    words === "" && !at.entered ? (
      <FindNow found={found} />
    ) : (
      <FindTasks entered={at.entered ? at.project : undefined} found={found} />
    ),
}

/** What a Task's row is said by, as the Window has it. */
function useTasksAt(entered?: ProjectId): TasksAt {
  const now = useLaterClock()
  const projects = useOffered()
  const windows = useHere((here) => here.windows)
  return useMemo(
    () => ({ entered, projects, now, windows }),
    [entered, projects, now, windows]
  )
}

/** Apart from the search, which so works no order out at a letter. */
function FindNow({ found }: Pick<FindProps, "found">) {
  const at = useTasksAt()
  const inbox = useInbox(useMenuProjects())
  const rows = useMemo(() => nowRows(inbox, at), [inbox, at])
  useLayoutEffect(() => found(rows), [found, rows])
  return null
}

function FindTasks({
  entered,
  found,
}: Pick<FindProps, "found"> & { entered?: ProjectId }) {
  const at = useTasksAt(entered)
  const lists = useLists()
  const rows = useMemo(() => taskRows(lists, at), [lists, at])
  useLayoutEffect(() => found(rows), [found, rows])
  return null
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
        aside: "Folder missing",
        verb: "Locate…",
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
