/**
 * The agents module's published language for TypeScript: its views, its
 * facts and the decoder a Pane reads events with.
 */
import type { Event } from "./generated/Event"
import type { Agents } from "./generated/agents/Agents"
import type { Body } from "./generated/agents/Body"
import type { Fact } from "./generated/agents/Fact"
import type { Item } from "./generated/agents/Item"
import type { ListedThread } from "./generated/agents/ListedThread"
import type { Stands } from "./generated/agents/Stands"
import type { TaskCan } from "./generated/agents/TaskCan"
import type { ModuleFile } from "./look"
import { VERSION } from "./generated/agents/VERSION"

export type { AccountUse } from "./generated/agents/AccountUse"
export type { AgentCounts } from "./generated/agents/AgentCounts"
export type { Agents } from "./generated/agents/Agents"
export type { ArcOf } from "./generated/agents/ArcOf"
export type { Archived } from "./generated/agents/Archived"
export type { Enter } from "./generated/agents/Enter"
export type { Hears } from "./generated/agents/Hears"
export type { Body } from "./generated/agents/Body"
export type { ChangedLines } from "./generated/agents/ChangedLines"
export type { ChangesAsk } from "./generated/agents/ChangesAsk"
export type { ChangedTurn } from "./generated/agents/ChangedTurn"
export type { TurnChanges } from "./generated/agents/TurnChanges"
export type { TurnFile } from "./generated/agents/TurnFile"
export type { Can } from "./generated/agents/Can"
export type { Now } from "./generated/agents/Now"
export type { Choice } from "./generated/agents/Choice"
export type { Cost } from "./generated/agents/Cost"
export type { Decision } from "./generated/agents/Decision"
export type { Defaults } from "./generated/agents/Defaults"
export type { Exit } from "./generated/agents/Exit"
export type { Fact } from "./generated/agents/Fact"
export type { SentBody } from "./generated/agents/SentBody"
export type { SentState } from "./generated/agents/SentState"
export type { SentTo } from "./generated/agents/SentTo"
export type { Failure } from "./generated/agents/Failure"
export type { Field } from "./generated/agents/Field"
export type { FieldValue } from "./generated/agents/FieldValue"
export type { Forked } from "./generated/agents/Forked"
export type { HarnessOption } from "./generated/agents/HarnessOption"
export type { Image } from "./generated/agents/Image"
export type { ImageData } from "./generated/agents/ImageData"
export type { ImageId } from "./generated/agents/ImageId"
export type { ImportMarks } from "./generated/agents/ImportMarks"
export type { Imported } from "./generated/agents/Imported"
export type { Input } from "./generated/agents/Input"
export type { Item } from "./generated/agents/Item"
export type { ItemId } from "./generated/agents/ItemId"
export type { Asking } from "./generated/agents/Asking"
export type { FromTask } from "./generated/agents/FromTask"
export type { CountedThread } from "./generated/agents/CountedThread"
export type { LatestTurn } from "./generated/agents/LatestTurn"
export type { ListedThread } from "./generated/agents/ListedThread"
export type { TaskCan } from "./generated/agents/TaskCan"
export type { TaskCard } from "./generated/agents/TaskCard"
export type { Calls } from "./generated/agents/Calls"
export type { Inbound } from "./generated/agents/Inbound"
export type { Inbounds } from "./generated/agents/Inbounds"
export type { SetInbound } from "./generated/agents/SetInbound"
export type { Stand } from "./generated/agents/Stand"
export type { Stands } from "./generated/agents/Stands"
export type { Mode } from "./generated/agents/Mode"
export type { SessionWent } from "./generated/agents/SessionWent"
export type { Was } from "./generated/agents/Was"
export type { Offer } from "./generated/agents/Offer"
export type { OptionChoice } from "./generated/agents/OptionChoice"
export type { OwnMode } from "./generated/agents/OwnMode"
export type { Shield } from "./generated/agents/Shield"
export type { OptionValue } from "./generated/agents/OptionValue"
export type { Output } from "./generated/agents/Output"
export type { PlanStep } from "./generated/agents/PlanStep"
export type { Pointer } from "./generated/agents/Pointer"
export type { Pointed } from "./generated/agents/Pointed"
export type { PointerWaits } from "./generated/agents/PointerWaits"
export type { PointingAsk } from "./generated/agents/PointingAsk"
export type { Posted } from "./generated/agents/Posted"
export type { QuestionState } from "./generated/agents/QuestionState"
export type { ReadAsk } from "./generated/agents/ReadAsk"
export type { Reaction } from "./generated/agents/Reaction"
export { REACTIONS } from "./generated/agents/REACTIONS"
export type { Found } from "./generated/agents/Found"
export type { Hit } from "./generated/agents/Hit"
export type { SearchAsk } from "./generated/agents/SearchAsk"
export type { Sent } from "./generated/agents/Sent"
export type { Settings } from "./generated/agents/Settings"
export type { Skill } from "./generated/agents/Skill"
export type { SlashCommand } from "./generated/agents/SlashCommand"
export type { Later } from "./generated/agents/Later"
export type { Moving } from "./generated/agents/Moving"
export type { There } from "./generated/agents/There"
export type { LaterAsk } from "./generated/agents/LaterAsk"
export type { Wake } from "./generated/agents/Wake"
export type { Woke } from "./generated/agents/Woke"
export type { WokeSeen } from "./generated/agents/WokeSeen"
export type { SeeWokeAsk } from "./generated/agents/SeeWokeAsk"
export type { StepState } from "./generated/agents/StepState"
export type { SessionTold } from "./generated/agents/SessionTold"
export type { TaskStep } from "./generated/agents/TaskStep"
export type { TaskStepState } from "./generated/agents/TaskStepState"
export type { OneSubagent } from "./generated/agents/OneSubagent"
export type { OneCrew } from "./generated/agents/OneCrew"
export type { Crew } from "./generated/agents/Crew"
export type { CrewAgent } from "./generated/agents/CrewAgent"
export type { CrewBrief } from "./generated/agents/CrewBrief"
export type { CrewEnded } from "./generated/agents/CrewEnded"
export type { CrewId } from "./generated/agents/CrewId"
export type { CrewStart } from "./generated/agents/CrewStart"
export type { CrewState } from "./generated/agents/CrewState"
export type { CrewView } from "./generated/agents/CrewView"
export type { Phase } from "./generated/agents/Phase"
export type { Subagent } from "./generated/agents/Subagent"
export type { SubagentId } from "./generated/agents/SubagentId"
export type { Subagents } from "./generated/agents/Subagents"
export type { SubagentState } from "./generated/agents/SubagentState"
export type { SubagentView } from "./generated/agents/SubagentView"
export type { ThreadId } from "./generated/agents/ThreadId"
export type { ThreadList } from "./generated/agents/ThreadList"
export type { ThreadSummary } from "./generated/agents/ThreadSummary"
export type { ThreadView } from "./generated/agents/ThreadView"
export type { ToolContent } from "./generated/agents/ToolContent"
export type { ToolKind } from "./generated/agents/ToolKind"
export type { ToolStatus } from "./generated/agents/ToolStatus"
export type { Touched } from "./generated/agents/Touched"
export type { Touching } from "./generated/agents/Touching"
export type { TouchKind } from "./generated/agents/TouchKind"
export type { DetailsLayout } from "./generated/agents/DetailsLayout"
export type { Doing } from "./generated/agents/Doing"
export type { DoingKind } from "./generated/agents/DoingKind"
export type { DoingNow } from "./generated/agents/DoingNow"
export type { Shows } from "./generated/agents/Shows"
export type { ThreadDoing } from "./generated/agents/ThreadDoing"
export type { ThreadsDoing } from "./generated/agents/ThreadsDoing"
export type { TurnId } from "./generated/agents/TurnId"
export type { Appearance } from "./generated/agents/Appearance"
export type { Fit } from "./generated/agents/Fit"
export type { Fitting } from "./generated/agents/Fitting"
export type { LayOut } from "./generated/agents/LayOut"
export type { Logged } from "./generated/agents/Logged"
export type { Previewed } from "./generated/agents/Previewed"
export type { VisualId } from "./generated/agents/VisualId"
export type { VisualPage } from "./generated/agents/VisualPage"
export type { TurnState } from "./generated/agents/TurnState"
export type { TurnView } from "./generated/agents/TurnView"
export type { Usage } from "./generated/agents/Usage"
export type { WhySupervised } from "./generated/agents/WhySupervised"
export type { WriteAsk } from "./generated/agents/WriteAsk"
export type { Written } from "./generated/agents/Written"

export { VERSION }

/**
 * The facts a list of Threads is read by: which Threads there are, in
 * what order, what each is called, where each one's work stands and the
 * Person's marks on it. A reply as it streams is none of them. Every
 * client's list follows these: the window's and the phone's.
 */
export const LIST_KINDS = [
  "thread.started",
  "message.posted",
  "message.steered",
  "message.edited",
  "turn.queued",
  "turn.started",
  "turn.ended",
  "thread.rewound",
  "thread.deleted",
  "thread.renamed",
  "thread.kind",
  "thread.planned",
  "thread.configured",
  "thread.stands",
  "question.asked",
  "question.answered",
  "question.closed",
  "thread.later",
  "thread.woke",
  "thread.woke_seen",
  "thread.switched",
  "thread.seen",
  "thread.unseen",
  "thread.archived",
  "thread.unarchived",
  "thread.pinned",
  "marks.moved",
  "thread.left",
  "thread.arrived",
  "subagent.started",
  "subagent.changed",
  "subagent.ended",
  "crew.started",
  "crew.progressed",
  "crew.ended",
  "wait.set",
  "wait.ended",
  "thread.listed",
] satisfies Fact["kind"][]

/** Every kind of fact; the compiler checks it against the generated union. */
const KINDS: ReadonlySet<string> = new Set(
  Object.keys({
    "thread.started": true,
    "message.posted": true,
    "turn.started": true,
    "turn.ended": true,
    "turn.queued": true,
    "message.steered": true,
    "message.edited": true,
    "thread.held": true,
    "thread.can": true,
    "thread.later": true,
    "thread.woke": true,
    "thread.woke_seen": true,
    "thread.seen": true,
    "thread.unseen": true,
    "thread.archived": true,
    "thread.unarchived": true,
    "thread.pinned": true,
    "marks.moved": true,
    "thread.rewound": true,
    "thread.deleted": true,
    "thread.renamed": true,
    "thread.kind": true,
    "thread.planned": true,
    "thread.listed": true,
    "thread.told": true,
    "thread.stands": true,
    "thread.switched": true,
    "thread.left": true,
    "thread.arrived": true,
    "thread.moved": true,
    "thread.configured": true,
    "thread.offered": true,
    "thread.used": true,
    "reply.grew": true,
    "thought.grew": true,
    "tool.started": true,
    "tool.changed": true,
    "tool.output": true,
    "plan.made": true,
    "plan.changed": true,
    "question.asked": true,
    "question.answered": true,
    "question.closed": true,
    "pointed.moved": true,
    "question.posting": true,
    "question.posted": true,
    "question.private": true,
    "item.reacted": true,
    "notice.posted": true,
    "subagent.started": true,
    "subagent.changed": true,
    "subagent.ended": true,
    "subagent.messaged": true,
    "crew.started": true,
    "crew.progressed": true,
    "crew.ended": true,
    "visual.shown": true,
    "issue.drafted": true,
    "issue.answered": true,
    "message.sent": true,
    "wait.set": true,
    "wait.ended": true,
  } satisfies Record<Fact["kind"], true>)
)

/** Every kind of Thread entry; the compiler checks it against the generated
 * union, so a kind added in Rust is listed here before it type-checks. */
export const BODY_KINDS: ReadonlySet<Body["kind"]> = new Set(
  Object.keys({
    message: true,
    thought: true,
    tool: true,
    plan: true,
    question: true,
    notice: true,
    moved: true,
    issue: true,
    visual: true,
    subagent: true,
    messaged: true,
    crew: true,
    sent: true,
  } satisfies Record<Body["kind"], true>) as Body["kind"][]
)

/**
 * The fact an event carries, or `null` when this window does not know it:
 * another module's event, a newer version, or a kind added since. Unknown
 * fields in a known payload are ignored, so an engine may be newer.
 */
export function decodeFact(event: Event): Fact | null {
  const known =
    event.module === "agents" &&
    event.version <= VERSION &&
    KINDS.has(event.kind) &&
    typeof event.payload === "object" &&
    event.payload !== null
  return known ? ({ kind: event.kind, payload: event.payload } as Fact) : null
}

/**
 * What a list does with `event` where its engine says each row whole
 * (`ThreadList.rows`, P4-5), so it works out nothing of a Task's:
 * - `row`: a held Task's row as it is now, to put in its place: the
 *   Task's part as `thread.listed` says it, with the reader's own parts
 *   kept (`withOwn`), or the row held standing where the engine said it
 *   stands for the reader (`withStands`);
 * - `read`: read that Task's row (`agents.tasks {task}`), as only the
 *   reader's read says their own parts: their marks, where it stands for
 *   another, an Arc's unread count, sum and what it hears, a wait's
 *   words, and a row not held yet;
 * - `mark`: the reader's own mark of a Task, not an Arc: a list that
 *   folds the reader's marks folds it, as one gesture asks one call; one
 *   that does not reads its row;
 * - `drop`: it was deleted, or left for another Project;
 * - `whole`: read the list, as many rows moved, or the title of a Task
 *   rows wait on;
 * - none: nothing of the list changed, or a `thread.listed` says it.
 * Another Person's marks are theirs: nothing of the list changes.
 */
export type RowHeard =
  | { row: ListedThread }
  | { read: string }
  | { mark: string }
  | { drop: string }
  | "whole"
  | undefined

export function heardRow(
  list: { tasks: readonly ListedThread[]; reader?: string },
  event: Event
): RowHeard {
  const fact = decodeFact(event)
  if (!fact) return undefined
  const held = (id: string | null | undefined) =>
    list.tasks.find((task) => task.id === id)
  const task = event.subject ?? undefined
  // Said for the reader, or with no Person, as before marks named one.
  const forReader = (person: string | undefined) =>
    person === undefined || list.reader === undefined || person === list.reader
  switch (fact.kind) {
    case "marks.moved":
    case "thread.arrived":
      return "whole"
    case "thread.renamed":
      // A row that waits on it names it by its title.
      return list.tasks.some((row) =>
        row.waits?.some((on) => on.subject === task)
      )
        ? "whole"
        : undefined
    case "thread.listed": {
      const { row } = fact.payload
      const was = held(row.id)
      const own =
        !was ||
        was.kind === "arc" ||
        row.kind === "arc" ||
        (row.waits?.length ?? 0) > 0
      return own ? { read: row.id } : { row: withOwn(row, was) }
    }
    case "thread.deleted":
      // An Arc's goes with the Arcs' sum, which the list's read says.
      return held(fact.payload.thread)?.kind === "arc"
        ? "whole"
        : { drop: fact.payload.thread }
    case "thread.left":
      return { drop: fact.payload.thread }
    case "thread.rewound":
      return held(fact.payload.thread)
        ? { read: fact.payload.thread }
        : undefined
    case "thread.kind":
      // An Arc's kind and what it hears are its Person's read.
      return task && held(task) ? { read: task } : undefined
    case "thread.stands": {
      const was = held(task)
      if (!was || !task) return undefined
      const { stands, can, person } = fact.payload
      return forReader(person)
        ? { row: withStands(was, stands, can) }
        : { read: task }
    }
    default: {
      if (!MARKS.has(fact.kind)) return undefined
      const person = "person" in fact.payload ? fact.payload.person : undefined
      if (!forReader(person) || !task) return undefined
      const was = held(task)
      if (!was) return undefined
      // An Arc's row is its reader's read, as for `thread.listed`: its
      // unread count and the Arcs' sum move with its marks.
      return was.kind === "arc" ? { read: task } : { mark: task }
    }
  }
}

/** The Person's marks of a Task, each a fact that names whose it is
 * (#3425). */
export const MARKS: ReadonlySet<Fact["kind"]> = new Set([
  "thread.seen",
  "thread.unseen",
  "thread.later",
  "thread.woke",
  "thread.woke_seen",
  "thread.pinned",
  "thread.archived",
  "thread.unarchived",
])

/** `row` standing where the engine said it stands for its reader, and,
 * where they hold `Manage`, with what it said they may do with it. */
export function withStands(
  row: ListedThread,
  stands: Stands,
  can?: TaskCan
): ListedThread {
  return { ...row, stands, ...(can && row.manages && { can }) }
}

/** Whether each field of a listed row is the Task's, the same for every
 * reader, or its reader's own, as the engine's `ListedThread::shared`
 * says them: one added to the row is named here, or the types refuse
 * it. */
const WHOSE = {
  id: "task",
  harness: "task",
  title: "task",
  updated_at: "task",
  was: "task",
  copy: "task",
  plan: "task",
  kind: "task",
  main: "task",
  plan_mode: "task",
  agent: "task",
  parent: "task",
  latest: "task",
  asking: "task",
  message: "task",
  waits: "task",
  archived: "task",
  changed_lines: "task",
  subagents: "task",
  crew: "task",
  crew_ended: "task",
  later: "reader",
  seen: "reader",
  rung: "reader",
  unread: "reader",
  hears: "reader",
  hidden: "reader",
  pinned: "reader",
  stands: "reader",
  can: "reader",
  manages: "reader",
  doing: "reader",
  stepped: "reader",
  compacting: "reader",
  limit_until: "reader",
  shows: "reader",
} satisfies Record<keyof ListedThread, "task" | "reader">

const OWN = (Object.keys(WHOSE) as (keyof ListedThread)[]).filter(
  (key) => WHOSE[key] === "reader"
)

/** `row`, the Task's part as `thread.listed` says it, with the reader's
 * own parts of `held`, the row they read. */
export function withOwn(row: ListedThread, held: ListedThread): ListedThread {
  const own: Partial<Record<keyof ListedThread, unknown>> = {}
  for (const key of OWN) if (held[key] !== undefined) own[key] = held[key]
  return { ...row, ...own } as ListedThread
}

/**
 * Whether this window knows the kind of entry `item` is. A newer engine's
 * view may hold one it does not, which its Thread leaves out (ADR 0103,
 * decision 10): no fact brings one, as `decodeFact` drops a kind it does
 * not know.
 */
export function knownItem(item: Item): boolean {
  return BODY_KINDS.has(item.body.kind)
}

/** How messages are sent with no `agents.toml`, as `banda look` gives it:
 * for before the first look. */
export const DEFAULT_AGENTS: Agents = {
  enter: "steer",
  seen_after: 2.5,
  waits_in_inbox: true,
  details: { order: [], hidden: [] },
}

/** The agents module's `agents.toml`. */
export const AGENTS_FILE: ModuleFile<Agents> = {
  name: "agents.toml",
  before: DEFAULT_AGENTS,
}
