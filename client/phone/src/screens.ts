/**
 * Which of the frame's screens holds what (#4452): the screens lie side
 * by side as the window's columns do, the list first and a Task beside
 * it. The rule is here, with no gesture in it: `frame.tsx` pages between
 * what this says.
 */
import type { ProjectId } from "@banda/contract"
import type { ListedThread } from "@banda/contract/agents"
import { NEW, oneRoute } from "@banda/contract/one"

import type { MARKS } from "./marks"
import type { Named, Row } from "./tasks"

/** What the second screen holds: a Task, by its Project and its ID, with
 * its row where the list has it; or one not started yet, of the Project
 * the Person names. */
export type Second =
  { project: ProjectId; task: string; row?: Row } | { starts: ProjectId }

/** What the Person chose for the second screen: a Task of the list, one
 * that `started` on this phone a moment ago and the list may not have
 * yet, or one they are starting. */
export type Chose =
  { project: ProjectId; task: string; started?: true } | { starts: ProjectId }

/** Whether a Task waits for its Person, as the engine says it: its
 * `calls` (`rowSaid` says which). One put off calls no one. */
export const waits = (task: ListedThread): boolean =>
  task.stands?.calls !== undefined

/** The list's groups, in their order: the Tasks whose turn is the
 * Person's, those open with nothing going on, and those at work. */
export const GROUPS = ["turn", "open", "working"] as const
export type Group = (typeof GROUPS)[number]

/** The group a Task lies in: the Person's turn as `waits` says, at work
 * as the engine's `stand` says, else open. */
export const groupOf = (task: ListedThread): Group =>
  waits(task) ? "turn" : task.stands?.stand === "working" ? "working" : "open"

/** The rows by their group, in the groups' order and each in the list's
 * own, the latest first; a group of none is left out. */
export const grouped = (
  rows: readonly Row[]
): { group: Group; data: Row[] }[] =>
  GROUPS.map((group) => ({
    group,
    data: rows.filter(({ task }) => groupOf(task) === group),
  })).filter(({ data }) => data.length > 0)

/** What a Task's Mark shows, by the design kit's names for the engine's
 * words: what calls first, then where it stands. A message held asks. */
export function shows(task: ListedThread): keyof typeof MARKS {
  const { stand, calls } = task.stands ?? {}
  if (calls === "asking" || calls === "held") return "asks"
  // A call this app does not know yet shows where the Task stands.
  if (calls === "failed" || calls === "done" || calls === "woke") return calls
  if (stand === "working" || stand === "later" || stand === "waits_on")
    return stand
  return "open"
}

/** How many Tasks wait for the Person beside the one on the second
 * screen: the count beside its back. */
export const waiting = (rows: readonly Row[], open: string | undefined) =>
  rows.filter(({ task }) => task.id !== open && waits(task)).length

/**
 * What the second screen holds. What the Person chose stays: a Task as
 * the list has it now, one that started here and is not listed yet, or
 * one they are starting. With nothing chosen, or a Task the list has no
 * more, the first Task that waits for them, else the latest (the list
 * comes latest first); nothing while there is no Task at all.
 */
export function second(
  rows: readonly Row[],
  chose: Chose | undefined
): Second | undefined {
  if (chose && "starts" in chose) return chose
  const of = (row: Row | undefined) =>
    row && { project: row.project, task: row.task.id, row }
  const listed = chose && rows.find(({ task }) => task.id === chose.task)
  if (listed) return of(listed)
  if (chose?.started) return { project: chose.project, task: chose.task }
  return of(rows.find(({ task }) => waits(task)) ?? rows[0])
}

/**
 * What the Person chose, as the frame keeps it once `beside` is drawn: a
 * Task that started here is a Task as any other once the list has it, so
 * gone from the list later it gives its place to the next.
 */
export const asListed = (
  chose: Chose | undefined,
  beside: Second | undefined
): Chose | undefined =>
  chose && "task" in chose && chose.started && beside && "row" in beside
    ? { project: chose.project, task: chose.task }
    : chose

/** The Project a new Task starts in until the Person names another: the
 * one of the Task on the second screen, or of the one being started
 * there, if it is among those shown, else
 * the first, which is No Project where the machine has no other. None
 * while no Project was read. */
export const startsIn = (
  projects: readonly Named[],
  beside: Second | undefined
): ProjectId | undefined => {
  const of = beside && ("starts" in beside ? beside.starts : beside.project)
  return (projects.find(({ id }) => id === of) ?? projects[0])?.id
}

/** The kind of a Task's Thread as a Pane, the Agents module's. */
const TASK = "agents.task"

/** The page's route to what the second screen holds, without its `#`:
 * a Task's Thread as its one Pane, or one not started, of a Project. The
 * place writes for the Pane, so the page draws no message box of its
 * own. */
export const routeTo = (second: Second): string =>
  oneRoute({
    project: "starts" in second ? second.starts : second.project,
    kind: TASK,
    shows: boxOf(second),
    writes: true,
  }).slice(1)

/** The name a box keeps what is written under: a Task's own, and one
 * name for a Task not started, whatever its Project, so naming another
 * Project takes nothing the Person wrote. */
export const boxOf = (second: Second): string =>
  "starts" in second ? NEW : second.task

/** The Task a Pane the page would open is, if it is one: what the page
 * tells once a Thread it started is a Task. */
export const taskOf = (pane: {
  kind: string
  args: { [key: string]: unknown }
}): string | undefined =>
  pane.kind === TASK && typeof pane.args.thread === "string"
    ? pane.args.thread
    : undefined
