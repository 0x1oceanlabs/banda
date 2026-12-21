/**
 * Which of the frame's screens holds what (#4452): the screens lie side
 * by side as the window's columns do, the list first and a Task beside
 * it. The rule is here, with no gesture in it: `frame.tsx` pages between
 * what this says.
 */
import type { ProjectId } from "@banda/contract"
import type { ListedThread } from "@banda/contract/agents"
import { NEW, oneRoute } from "@banda/contract/one"

import { FIRST } from "./hosts"
import type { MARKS } from "./marks"
import type { Named, Reached, Row } from "./tasks"

/** A new Task is addressed to one Project on one machine. */
export type Start = { machine: string; starts: ProjectId }

/** What the second screen holds: a Task, by its machine, its Project and
 * its ID, with its row where the list has it; or one not started yet, of
 * the machine and the Project the Person names. */
export type Second =
  { machine: string; project: ProjectId; task: string; row?: Row } | Start

/** What the Person chose for the second screen: a Task of the list, one
 * that `started` on this phone a moment ago and the list may not have
 * yet, or one they are starting. */
export type Chose =
  { machine: string; project: ProjectId; task: string; started?: true } | Start

/** A machine that is merely offline keeps the screen and its draft.
 * If it left or refused the phone, turn back to the list. */
export const missing = (
  machines: readonly Pick<Reached, "key" | "status">[],
  chose: Chose | undefined
) =>
  !!chose &&
  !machines.some(
    ({ key, status }) => key === chose.machine && status.state !== "refused"
  )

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
export const waiting = (rows: readonly Row[], open: Row | undefined) =>
  rows.filter((row) => row !== open && waits(row.task)).length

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
    row && {
      machine: row.machine,
      project: row.project,
      task: row.task.id,
      row,
    }
  const listed =
    chose &&
    rows.find(
      ({ machine, task }) => task.id === chose.task && machine === chose.machine
    )
  if (listed) return of(listed)
  if (chose?.started)
    return { machine: chose.machine, project: chose.project, task: chose.task }
  return of(rows.find(({ task }) => waits(task)) ?? rows[0])
}

/** Keep a page for what the Person chose. Until a swipe begins the
 * default row can change machines without loading either one's page. */
export function onSwipe(chose: Chose | undefined, beside: Second | undefined) {
  if (!beside || "starts" in beside) return chose
  const { machine, project, task } = beside
  if (
    chose &&
    "task" in chose &&
    chose.machine === machine &&
    chose.task === task
  )
    return chose
  return { machine, project, task }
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
    ? { machine: chose.machine, project: chose.project, task: chose.task }
    : chose

/** Keep unavailable machines in the picker, but never start work on
 * one whose link is down or whose Projects are still unknown. */
const canStart = (machine: Pick<Reached, "projects" | "status">) =>
  machine.status.state === "open" && machine.projects.length > 0

/** When the chosen Project disappears, the draft stays unaddressed
 * until the Person picks again, even if only No Project remains. */
export function projectOf(projects: readonly Named[], chosen?: ProjectId) {
  const named = projects.find(({ id }) => id === chosen)
  return { named, canPick: projects.length > (named ? 1 : 0) }
}

/** A fresh start takes the open Task's machine and Project where
 * available, else the first that can start work. Reopening New keeps
 * the choice the Person made, even if they must now pick again. */
export const startsIn = (
  machines: readonly Pick<Reached, "key" | "status" | "projects">[],
  beside: Second | undefined
): Start | undefined => {
  const has = machines.filter(canStart)
  const on = has.find(({ key }) => key === beside?.machine) ?? has[0]
  if (!on) return undefined
  if (
    beside &&
    "starts" in beside &&
    machines.some(({ key }) => key === beside.machine)
  )
    return beside
  const of =
    beside?.machine === on.key && "project" in beside
      ? beside.project
      : undefined
  const starts = (on.projects.find(({ id }) => id === of) ?? on.projects[0]!).id
  return { machine: on.key, starts }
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
    shows: "starts" in second ? NEW : second.task,
    writes: true,
  }).slice(1)

/** Existing drafts at the first machine keep their old names. Other
 * machines have their own drafts, even with matching Task IDs. One
 * draft follows a new Task across a choice of machine or Project. */
export const boxOf = (second: Second): string =>
  "starts" in second
    ? NEW
    : second.machine === FIRST
      ? second.task
      : `${second.machine}:${second.task}`

/** The Task a Pane the page would open is, if it is one: what the page
 * tells once a Thread it started is a Task. */
export const taskOf = (pane: {
  kind: string
  args: { [key: string]: unknown }
}): string | undefined =>
  pane.kind === TASK && typeof pane.args.thread === "string"
    ? pane.args.thread
    : undefined
