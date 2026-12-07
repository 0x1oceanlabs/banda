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
  Choice,
  CrewBrief,
  ListedThread,
  Later,
  Subagents,
} from "@banda/contract/agents"
import { mayArchive, saidOf } from "@banda/ui/status"
import {
  type Answering,
  type Listed,
  type ListedLater,
  type ListedSubagents,
  NO_REASON,
  paneOf,
  type PaneState,
} from "@banda/ui/pane"
import { archiveHolds } from "./list"
import { markOf } from "./marks"
import { headline } from "../asking/asking"
import { threadPane } from "../ThreadPane"
import { workWords } from "../thread/subagents"
import { endedNote } from "../thread/crew"
import { progress, waiting } from "../thread/plan"

/** The agents module's actions a toast's buttons run (index.ts). */
export const ANSWER = "agents.answer"
export const RETRY = "agents.retry"
export const SHOW = "agents.show"

/**
 * What answers a Thread's call there and then (ADR 0056, decision 3): the
 * first Question's Allow and Deny, when a click answers it; Sign in, or
 * Try again, for a turn that failed. None otherwise: Open, its toast's
 * own, opens the Thread.
 */
export function answersOf(
  thread: ListedThread,
  mark: Listed["mark"],
  project: ProjectId
): Answering[] {
  if (mark === "asking") {
    const asking = thread.asking[0]
    if (!asking?.choices?.length) return []
    return choicesOf(asking.choices).map((choice) => ({
      label: choice.name,
      action: ANSWER,
      args: { project, item: asking.item, choice: choice.id },
    }))
  }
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

/** The choices a toast shows: the first that allows once and the first
 * that does not, else the first two. */
function choicesOf(choices: readonly Choice[]): Choice[] {
  const allow = choices.find((choice) => choice.allows && !choice.always)
  const deny = choices.find((choice) => !choice.allows)
  return allow && deny ? [allow, deny] : choices.slice(0, 2)
}

export function listedOf(
  thread: ListedThread,
  harness: string,
  project?: ProjectId,
  /** `agents.toml` keeps a Task whose Plan waits for its Person in Your
   * turn (ADR 0163, decision 6). */
  holds = false
): Listed {
  const mark = markOf(thread)
  const { latest } = thread
  const planned = progress(thread.plan)
  // What it waits on, all of it: `standOf` says whether it stands
  // Waits on (ADR 0168, decision 1).
  const waits = thread.waits?.length
    ? thread.waits.map(({ label, since }) => ({ label, since }))
    : undefined
  // Held by a step that waits, as this window works it out: `standOf`
  // reads the engine's word before it, where the Task carries one (ADR
  // 0169). Its row says what the step needs wherever the engine keeps it
  // its Person's, whatever else calls them, by that word where it is read.
  const { stands } = thread
  const held = holds && planned?.waits
  const word = saidOf({ stands, mark })
  const needs = planned?.waits && (word ? word.stand === "turn" : held)
  const calls =
    mark === "asking"
      ? thread.asking[0] && headline(thread.asking[0].title)
      : mark === "failed"
        ? latest?.reason || NO_REASON
        : mark === "done"
          ? (endedOf(thread) ?? latest?.note)
          : // Held at rest by a step that waits, it says what the step
            // needs, as a Question says its title.
            needs && mark === "rest"
            ? waiting(thread.plan)?.needs
            : undefined
  // What its Agent told its Person as its turn went into the wait (ADR
  // 0168): a card's line 2 says it after "Waits on".
  const waitNote = waits && latest?.into_wait ? latest.note : undefined
  const asker = mark === "asking" ? thread.asking[0]?.asker : undefined
  const answers = project ? answersOf(thread, mark, project) : []
  // A Thread is titled by its first message: that says nothing new.
  const line = thread.message?.split("\n", 1)[0].trim()
  const said = line && line !== thread.title ? line : undefined
  // A finished turn that calls when unseen: "Mark as unread" makes it call
  // again (ADR 0077, decision 6).
  const unseen = markOf({ ...thread, asking: [], seen: undefined })
  const seenNow =
    latest && (unseen === "done" || unseen === "failed")
      ? thread.seen === latest.turn
      : undefined
  // Archived while it may be and nothing happened in it since, both by
  // its host's times (ADR 0096, decision 4); the Archive counts from it.
  const archivedAt =
    archiveHolds(thread) && mayArchive({ mark })
      ? thread.archived?.at
      : undefined
  return {
    id: thread.id,
    title: thread.title || "New Task",
    ...(thread.copy !== undefined ? { copy: thread.copy } : {}),
    mark,
    changed: thread.updated_at,
    ...(latest?.state === "running" ? { began: latest.began } : {}),
    ...(thread.doing ? { doing: thread.doing } : {}),
    ...(thread.stepped !== undefined ? { stepped: thread.stepped } : {}),
    ...(thread.compacting ? { compacting: true as const } : {}),
    ...(thread.limit_until !== undefined
      ? { limitUntil: thread.limit_until }
      : {}),
    ...(thread.shows ? { shows: thread.shows } : {}),
    ...(thread.changed_lines ? { changedLines: thread.changed_lines } : {}),
    ...(planned ? { plan: planned } : {}),
    ...(held ? { held: true as const } : {}),
    ...(waits ? { waitsOn: waits } : {}),
    ...(waitNote ? { waitNote } : {}),
    ...(stands ? { stands } : {}),
    ...(thread.subagents || thread.crew
      ? { subagents: subagentsOf(thread.subagents, thread.crew) }
      : {}),
    ...(thread.crew ? { crew: thread.crew } : {}),
    ...(calls ? { calls } : {}),
    ...(asker ? { asker } : {}),
    ...(answers.length ? { answers } : {}),
    ...(said ? { said } : {}),
    ...(harness ? { by: harness } : {}),
    ...(thread.harness ? { harness: thread.harness } : {}),
    agent: thread.agent,
    ...(thread.parent ? { parent: thread.parent } : {}),
    ...(thread.was !== undefined ? { was: thread.was } : {}),
    ...(seenNow !== undefined ? { seen: seenNow } : {}),
    ...(archivedAt === undefined
      ? {}
      : { archived: true as const, archivedAt }),
    pane: threadPaneOf(thread),
    ...(thread.later ? { later: laterOf(thread.later) } : {}),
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
  someday,
  by,
  woke,
  woke_seen,
}: Later): ListedLater {
  return {
    at,
    ...(until === undefined ? {} : { until }),
    ...(someday ? { someday: true } : {}),
    ...(by.kind === "agent" ? { byAgent: true } : {}),
    ...(woke ? { woke } : {}),
    ...(woke_seen ? { wokeSeen: true } : {}),
  }
}

/** The Thread Pane that shows `thread`. */
export function threadPaneOf(thread: ListedThread): PaneState {
  const { id, harness, title } = thread
  return paneOf(threadPane, { thread: id, harness, title })
}
