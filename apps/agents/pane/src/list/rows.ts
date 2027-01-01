/**
 * Each Thread as the sidebar lists it (ADR 0008): its title and the one
 * before it, its mark, what its work does now (ADR 0099), what calls its
 * Person (a Question, why it failed, or what its Agent told it of its
 * turn, ADR 0057), how many lines its last turn that ended changed (ADR
 * 0098, decision 8), its sub-agents (ADR 0103, decision 32), whether they
 * saw how it ended and whether they archived it, what it was last asked, its Agent, the Thread whose Agent
 * started it (ADR 0098, decision 24), and the Pane a click opens.
 * The window arranges the rows; this says only what each one is. Pure, so
 * plain tests cover it.
 */
import type { ProjectId } from "@banda/contract"
import type {
  Asking,
  Choice,
  CrewBrief,
  ListedThread,
  Later,
  Subagents,
} from "@banda/contract/agents"
import { atRest, markSaid } from "@banda/ui/status"
import {
  type Answering,
  type Listed,
  type ListedAsk,
  type ListedLater,
  type ListedSubagents,
  type Need,
  NO_REASON,
  paneOf,
  type PaneState,
} from "@banda/ui/pane"
import { archiveHolds, archivedAt, tells } from "./list"
import type { Shown } from "./sent"
import { headline } from "../asking/asking"
import { threadPane } from "../ThreadPane"
import { workWords } from "../thread/subagents"
import { endedNote } from "../thread/crew"
import { progress, waiting } from "../thread/plan"
import { refusedAsAsked } from "./marks"

/** The agents module's actions a toast's buttons run (index.ts). */
export const ANSWER = "agents.answer"
export const RETRY = "agents.retry"
export const SHOW = "agents.show"

/**
 * What answers a turn that failed there and then (ADR 0056, decision 3):
 * Sign in, or Try again. None otherwise: Open, its toast's own, opens the
 * Thread.
 */
function againOf(
  thread: ListedThread,
  mark: Listed["mark"],
  project: ProjectId
): Answering[] {
  const { latest } = thread
  if (mark !== "failed" || !latest) return []
  if (latest.failure?.class === "sign_in")
    return [
      {
        label: "Sign in",
        action: SHOW,
        args: { project, thread: thread.id, harness: thread.harness },
      },
    ]
  return [
    {
      label: "Try again",
      action: RETRY,
      args: { project, turn: latest.turn },
    },
  ]
}

/** What answers the Question `asking` there and then (ADR 0056, decision
 * 3), when a click does: its Allow and Deny. */
const answering = (asking: Asking, project: ProjectId): Answering[] =>
  choicesOf(asking.choices ?? []).map((choice) => ({
    label: choice.name,
    action: ANSWER,
    args: { project, item: asking.item, choice: choice.id },
  }))

/** The Question `asking` as it calls: what it says, who asks, and what
 * answers it. */
function askOf(asking: Asking, project?: ProjectId): ListedAsk {
  const answers = project ? answering(asking, project) : []
  return {
    by: asking.item,
    calls: headline(asking.held ?? asking.title),
    ...(asking.asker ? { asker: asking.asker } : {}),
    ...(asking.held ? { heldMessage: true as const } : {}),
    ...(answers.length ? { answers } : {}),
  }
}

/** The choices a toast shows: the first that allows once and the first
 * that does not, else the first two. */
function choicesOf(choices: readonly Choice[]): Choice[] {
  const allow = choices.find((choice) => choice.allows && !choice.always)
  const deny = choices.find((choice) => !choice.allows)
  return allow && deny ? [allow, deny] : choices.slice(0, 2)
}

/** Whether a wait is what an Arc asked to be told of other Tasks (ADR
 * 0220), by its source: an Arc has it for good, so no Task stands
 * Waits on for it, and it is nothing on an Arc's desk. */
export const isNews = ({ source }: { source: string }): boolean =>
  source === "agents.tasks"

/** The wait an Arc told of every Task has, by its source and subject. */
export const EVERY = { source: "agents.tasks", subject: "person" }

const isEvery = ({ source, subject }: { source: string; subject: string }) =>
  source === EVERY.source && subject === EVERY.subject

/** What of `thread` waits for its Person (`Listed.needs`): its open
 * Questions, then the steps of its Plan that wait. */
export function needsOf({
  asking,
  plan,
}: Pick<ListedThread, "asking" | "plan">): Need[] {
  return [
    ...asking.map(({ item, asked, held, title, asker }) => ({
      id: item,
      item,
      ...(asker && { who: asker }),
      words: headline(held ?? title),
      ...(asked !== undefined && { at: asked }),
    })),
    ...(plan ?? []).flatMap(({ state, text, needs, at }, index) =>
      state === "waits"
        ? [
            {
              id: `step:${index}`,
              ...(at && { item: at }),
              words: text,
              step: true as const,
              ...(needs && { under: needs }),
            },
          ]
        : []
    ),
  ]
}

export function listedOf(
  thread: Shown,
  harness: string,
  project?: ProjectId
): Listed {
  // Its mark is its engine's word (ADR 0169): at work, or what calls.
  const { stands, latest } = thread
  const mark = markSaid(stands)
  const planned = progress(thread.plan)
  // What it waits on, all of it: its engine says whether it stands
  // Waits on (ADR 0168, decision 1), never on what an Arc asked to be told
  // of other Tasks (ADR 0220).
  const waits = thread.waits?.length
    ? thread.waits.map(({ source, label, since, words }) => ({
        label,
        since,
        ...(words && { words }),
        ...(isNews({ source }) && { news: true as const }),
      }))
    : undefined
  // Its row says what a step that waits needs wherever its engine keeps
  // it its Person's and nothing calls them aloud: held, or woken.
  const needs =
    stands?.stand === "turn" && mark === "rest"
      ? waiting(thread.plan)?.needs
      : undefined
  // Each Question that waits, the first asked first: its row says that
  // one, and the Person is told of each (#3760).
  const asks =
    mark === "asking" ? thread.asking.map((one) => askOf(one, project)) : []
  const [first] = asks
  const forPerson = needsOf(thread)
  // Why its Harness declined the latest command, which calls as done.
  const refusedWhy = refusedAsAsked(latest?.failure)
    ? latest?.reason
    : undefined
  const calls =
    mark === "asking"
      ? first?.calls
      : mark === "failed"
        ? latest?.reason || NO_REASON
        : mark === "done"
          ? (endedOf(thread) ?? refusedWhy ?? latest?.note)
          : needs
  // What its Agent told its Person as its turn went into the wait (ADR
  // 0168): a card's line 2 says it after "Waits on".
  const waitNote = waits && latest?.into_wait ? latest.note : undefined
  const answers =
    first?.answers ?? (project ? againOf(thread, mark, project) : [])
  // A Thread is titled by its first message: that says nothing new.
  const line = thread.message?.split("\n", 1)[0].trim()
  const said = line && line !== thread.title ? line : undefined
  // Whether its Person saw what its latest turn tells, where it tells
  // anything and the Task is not at work: "Mark as unread" offers on it.
  const seenNow =
    latest && mark !== "working" && tells(thread)
      ? thread.seen === latest.turn
      : undefined
  // While its next turn runs or as it failed, by one before its Person saw.
  const finished =
    tells(thread) === "done" ||
    (thread.seen !== undefined && thread.seen !== latest?.turn)
  // Archived while it may be and nothing happened in it since, both by
  // its host's times (ADR 0096, decision 4); the Archive counts from it.
  // A held message from an untrusted Project can call while the Task
  // is closed. It does not undo the Close or take away its Undo.
  const closed =
    thread.closing !== undefined || thread.archived?.by !== undefined
  const archived = closed || (archiveHolds(thread) && atRest({ mark }))
  const closeId = thread.archived?.close_id ?? thread.closing
  const scope = closed
    ? "closed"
    : thread.hidden && !thread.archived
      ? "mine"
      : true
  return {
    id: thread.id,
    title: thread.title || "New Task",
    ...(thread.copy !== undefined ? { copy: thread.copy } : {}),
    // An Arc, as its engine says it (ADR 0187): its place among its
    // Person's, its count of unread messages, which nothing here adds, and
    // whose it is where it is another member's.
    ...(thread.kind === "arc"
      ? {
          arc: {
            ...(thread.place !== undefined ? { place: thread.place } : {}),
            ...(thread.unread ? { unread: thread.unread } : {}),
            ...(thread.of ? { of: thread.of } : {}),
            ...(thread.waits?.some(isEvery) ? { every: true as const } : {}),
            ...(typeof thread.hears === "object"
              ? { hears: thread.hears.projects }
              : {}),
          },
        }
      : {}),
    mark,
    changed: thread.updated_at,
    ...(latest?.state === "running" ? { began: latest.began } : {}),
    ...(thread.doing ? { doing: thread.doing } : {}),
    ...(thread.stepped !== undefined ? { stepped: thread.stepped } : {}),
    ...(thread.limit_until !== undefined
      ? { limitUntil: thread.limit_until }
      : {}),
    ...(thread.shows ? { shows: thread.shows } : {}),
    ...(thread.changed_lines ? { changedLines: thread.changed_lines } : {}),
    ...(thread.plan_mode ? { planMode: true } : {}),
    ...(planned ? { plan: planned } : {}),
    ...(waits ? { waitsOn: waits } : {}),
    ...(waitNote ? { waitNote } : {}),
    ...(stands ? { stands } : {}),
    ...(thread.subagents || thread.crew
      ? { subagents: subagentsOf(thread.subagents, thread.crew) }
      : {}),
    ...(thread.crew ? { crew: thread.crew } : {}),
    ...(calls ? { calls } : {}),
    ...(first?.asker ? { asker: first.asker } : {}),
    ...(first?.heldMessage ? { heldMessage: true as const } : {}),
    ...(answers.length ? { answers } : {}),
    // None, a moment after the last is answered: then nothing is told.
    ...(mark === "asking" ? { asks } : {}),
    ...(forPerson.length ? { needs: forPerson } : {}),
    ...(said ? { said } : {}),
    ...(harness ? { by: harness } : {}),
    ...(thread.harness ? { harness: thread.harness } : {}),
    agent: thread.agent,
    ...(thread.parent ? { parent: thread.parent } : {}),
    ...(thread.was !== undefined ? { was: thread.was } : {}),
    ...(seenNow !== undefined ? { seen: seenNow } : {}),
    ...(finished ? { finished } : {}),
    ...(archived && { archived: scope, archivedAt: archivedAt(thread) }),
    ...(archived && closeId && { closeId }),
    pane: threadPaneOf(thread),
    ...(thread.later ? { later: laterOf(thread.later) } : {}),
    ...(thread.pinned === undefined ? {} : { pinned: thread.pinned }),
    ...(thread.can ? { can: thread.can } : {}),
    ...(thread.manages === undefined ? {} : { manages: thread.manages }),
  }
}

/** A Thread's direct sub-agents as the sidebar reads them (ADR 0103,
 * decision 32): line 2's words are the live line's, its Crew's at work
 * first, "Crew audit-routes · Fix 4/7". */
function subagentsOf(
  { working, failed, only }: Subagents = { working: 0, failed: 0 },
  crew?: CrewBrief
): ListedSubagents {
  const said = crew ? crewWords(crew) : workWords(working, only)
  return { working, failed, ...(said ? { said } : {}) }
}

/** What a done Thread's call says of the Crew its latest turn went on
 * from: "Crew audit-routes finished · 2 failed" (ADR 0103, decision 33).
 * It rings as the turn's done does: a Crew has no sound of its own. */
function endedOf({ crew_ended }: ListedThread): string | undefined {
  return crew_ended
    ? endedNote(crew_ended.title, crew_ended.state, crew_ended.failed)
    : undefined
}

/** A Crew at work as line 2 says it: "Crew audit-routes · Fix 4/7", or
 * its name alone before any phase. */
export function crewWords({ title, phase, done, of }: CrewBrief): string {
  return phase ? `Crew ${title} · ${phase} ${done}/${of}` : `Crew ${title}`
}

/** A Thread's Later as the sidebar reads it (ADR 0074): Someday's too,
 * which keeps no time, as one until done keeps none (ADR 0098, decision
 * 12). */
function laterOf({
  at,
  until,
  resume,
  someday,
  by,
  woke,
  woke_seen,
}: Later): ListedLater {
  return {
    at,
    ...(until === undefined ? {} : { until }),
    ...(resume && { resume }),
    ...(someday ? { someday: true } : {}),
    // One that goes on by itself is Banda's or its Person's, never its Agent's.
    ...(by.kind === "agent" && !resume ? { byAgent: true } : {}),
    ...(woke ? { woke } : {}),
    ...(woke_seen ? { wokeSeen: true } : {}),
  }
}

/** The Thread Pane that shows `thread`. */
export function threadPaneOf(thread: ListedThread): PaneState {
  const { id, harness, title } = thread
  return paneOf(threadPane, { thread: id, harness, title })
}
