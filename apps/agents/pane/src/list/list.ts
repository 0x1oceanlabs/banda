/**
 * A Project's Threads, as the sidebar holds them: the list it read, then
 * each fact applied, and what each one at work does as `agents.doing` says
 * it. Pure, so plain tests cover it.
 */
import type { Engine, Event, EventFilter, ProjectId } from "@banda/contract"
import {
  decodeFact,
  type DoingNow,
  type Fact,
  heardRow,
  LIST_KINDS,
  MARKS,
  type ListedThread,
  type ThreadList,
  type ThreadsDoing,
  withStands,
} from "@banda/contract/agents"
import { sameData } from "@banda/core/react"
import {
  type Part,
  READ_AGAIN,
  readPart,
  type Source,
} from "@banda/ui/hooks/use-live"
import type { Left } from "@banda/ui/pane"
import { atRest, markSaid } from "@banda/ui/status"
import { waiting } from "../thread/plan"
import { refusedAsAsked } from "./marks"

/** How much of a message the list keeps, as the engine does. */
export const LISTED_MESSAGE = 200

export async function readThreads(
  engine: Engine,
  project: ProjectId
): Promise<ThreadList> {
  return withLeft(await engine.call("agents.tasks", {}, { project }))
}

/** `list` with those that left before it read, as the engine kept them: a
 * window that was closed as one moved follows it as it opens. */
export function withLeft(list: ThreadList): ThreadList {
  const rest: ThreadList & { left?: readonly Left[] } = { ...list }
  delete rest.left
  const left = list.went?.map(({ thread, to, at }): Left => ({
    item: thread,
    to,
    at,
  }))
  return left ? ({ ...rest, left } as ThreadList) : rest
}

/**
 * The facts the list follows: which Threads there are, in what order, what
 * each is called, where each one's work stands, and the Person's marks on
 * it, which its host keeps (ADR 0096). A streaming reply never reaches it.
 */
export const THREADS_FILTER = {
  module: "agents",
  kinds: LIST_KINDS,
} satisfies EventFilter

/** The Threads that left the list for another Project: those the
 * engine kept as it was read, then each as it leaves (ADR 0150,
 * decision 7). */
export function leftOf(state: ThreadList): readonly Left[] | undefined {
  return (state as ThreadList & { left?: readonly Left[] }).left
}

/** A Project's Threads, read and then followed. Keep it in `useMemo`. */
export function threadsSource(
  engine: Engine,
  project: ProjectId
): Source<ThreadList> {
  return {
    read: () => readThreads(engine, project),
    filter: THREADS_FILTER,
    apply: (state, event) => {
      if (state.rows) return followRows(engine, project, state, event)
      if (!readsAgain(state, event)) return applyThreads(state, event)
      const task = rowOf(event)
      return task
        ? readPart(() => readRow(engine, project, task, event.seq))
        : READ_AGAIN
    },
  }
}

/**
 * The list after `event`, from an engine that says each row whole (P4-5,
 * `heardRow`): a Task's row put in place by its time, the latest first,
 * with its reader's own parts kept; the reader's own mark folded, as one
 * gesture asks one call; one read where only the reader's read says it;
 * one dropped; or the list read whole.
 */
function followRows(
  engine: Engine,
  project: ProjectId,
  state: ThreadList,
  event: Event
) {
  const heard = heardRow(state, event)
  if (heard === undefined) return state
  if (heard === "whole") return READ_AGAIN
  if ("read" in heard)
    return readPart(() => readRow(engine, project, heard.read, event.seq))
  if ("drop" in heard || "mark" in heard) return applyThreads(state, event)
  return { ...state, tasks: placed(state.tasks, heard.row), at: event.seq }
}

/** `tasks` with `row` in place of the row of its ID, if any, at its place
 * by its time (`placeOf`). */
export function placed(
  tasks: readonly ListedThread[],
  row: ListedThread
): ListedThread[] {
  const others = tasks.filter((thread) => thread.id !== row.id)
  others.splice(placeOf(others, row), 0, row)
  return others
}

/**
 * The one Task whose row is read again after `event`, which `readsAgain`
 * said the list cannot tell: the rest of the list stands as it was. None
 * where the list is read whole: many marks changed at once, a Task that
 * came from another Project, another's new title, which the rows that
 * wait on it say, or an Arc deleted, whose row goes and the Arcs' sum
 * with it.
 */
export function rowOf(event: Event): string | undefined {
  const fact = decodeFact(event)
  switch (fact?.kind) {
    case "marks.moved":
    case "thread.arrived":
    case "thread.renamed":
    case "thread.deleted":
      return undefined
    case "thread.rewound":
      return fact.payload.thread
    default:
      return event.subject ?? undefined
  }
}

/**
 * Reads `task`'s row as the list has it (`agents.tasks {task}`), and says
 * how the list takes it at `seq`: the row in its place by its time, the
 * latest first, with the Arcs' sum read beside it, and holding the facts
 * of it that came before the read. A Task the engine has no row of, as
 * one deleted since, leaves the list. An engine from before, which knows
 * no `task` and lists them all, fails it, as a refusal does: the list is
 * read whole.
 */
export async function readRow(
  engine: Engine,
  project: ProjectId,
  task: string,
  seq: number
): Promise<Part<ThreadList>> {
  const read = await engine.call("agents.tasks", { task }, { project })
  const [row, ...more] = read.tasks
  if (more.length > 0 || (row && row.id !== task))
    throw new Error(`agents.tasks read no row of its own for ${task}`)
  const at = Math.max(seq, read.at)
  return {
    view: (view) => {
      const tasks = row
        ? placed(view.tasks, row)
        : view.tasks.filter((thread) => thread.id !== task)
      const arcs = read.arcs ?? view.arcs
      return {
        ...view,
        tasks,
        ...(arcs && { arcs }),
        at: Math.max(view.at, at),
      }
    },
    covers: (event) => event.seq <= at && rowOf(event) === task,
  }
}

/** Where `row` goes among `tasks`, the latest first, as the engine orders
 * them (`store::thread_rows`' `ORDER BY`): by `updated_at`, then by ID,
 * both descending. */
function placeOf(tasks: readonly ListedThread[], row: ListedThread): number {
  const after = tasks.findIndex(
    (thread) =>
      thread.updated_at < row.updated_at ||
      (thread.updated_at === row.updated_at && thread.id < row.id)
  )
  return after === -1 ? tasks.length : after
}

/** The facts that may move how many messages an Arc's Person has not
 * read, or whether it counts in its list's sum (the engine's `UNREAD`):
 * a turn's end, as what its Agent wrote in it reaches the list then (a
 * reply as it grows never does), and the Person's marks. A turn's start
 * is not one: it moves the count only of an Arc never seen, and its end
 * reads it. */
const MOVES_UNREAD: ReadonlySet<Fact["kind"]> = new Set([
  "turn.ended",
  "thread.seen",
  "thread.unseen",
  "thread.archived",
  "thread.unarchived",
  "thread.deleted",
])

/**
 * Whether the list is read again, as only the engine knows what it is
 * now. Each seldom happens:
 * - a Thread of the list went back to before a message (ADR 0027): its
 *   latest turn and message are then earlier ones, and a seen that named
 *   a turn taken out names none (ADR 0096, decision 2);
 * - whom its Tasks call was chosen anew in `agents.toml`, or a window from
 *   before moved its marks to the host (ADR 0096, decision 9), all in one
 *   fact;
 * - a Thread came, whole, from another Project (ADR 0098, decision 14);
 * - what a Thread waits on changed (ADR 0168), or a Task one of them
 *   waits on took another title: only the engine keeps its waits, their
 *   labels and whether its latest turn went into one;
 * - a Thread of the list became an Arc or a Task again, or was put at
 *   another place among the Arcs, or what an Arc's Person has not read may
 *   have moved: only the engine counts an Arc's unread messages and their
 *   sum (ADR 0187, decision 8);
 * - a waiting message changed, was taken back, or waits in a turn of its
 *   own as the turn that ran could not take it (#3820): only the engine
 *   knows which message is its latest then;
 * - a turn ended silent: only the engine knows which turn before it their
 *   Person is told of (#5390);
 * - the engine said where a Thread stands for another Person than the
 *   list's reader (#3425): only the engine reads where it stands for the
 *   reader. The reader's own marks fold, as one gesture asks one call.
 */
export function readsAgain(state: ThreadList, event: Event): boolean {
  const fact = decodeFact(event)
  if (fact?.kind === "marks.moved" || fact?.kind === "thread.arrived")
    return true
  if (fact?.kind === "thread.renamed")
    return state.tasks.some((thread) =>
      thread.waits?.some((wait) => wait.subject === event.subject)
    )
  if (fact?.kind === "thread.rewound")
    return state.tasks.some((thread) => thread.id === fact.payload.thread)
  const row = state.tasks.find((thread) => thread.id === event.subject)
  if (!fact || !row) return false
  if (whoseIs(state, fact) === "another") return fact.kind === "thread.stands"
  // Not one by its own Agent's name: a notice opened that turn, or a restart
  // cut it and it goes on, so no message is the latest for it.
  if (fact.kind === "turn.queued")
    return !(event.author.kind === "agent" && event.author.id === row.agent)
  return (
    movesSubagents(fact) ||
    fact.kind === "message.edited" ||
    (fact.kind === "turn.ended" &&
      (fact.payload.state === "withdrawn" || fact.payload.silent)) ||
    fact.kind === "wait.set" ||
    fact.kind === "wait.ended" ||
    fact.kind === "thread.kind" ||
    (row.kind === "arc" && MOVES_UNREAD.has(fact.kind))
  )
}

/**
 * Whose a mark or a `thread.stands` is, as the list follows them (#3425):
 * its `reader`'s, whose marks the engine read it with, or `another`'s,
 * which the list does not fold. None for any other fact, and for one
 * said before marks named a Person or a list from an engine before that,
 * which fold as they did.
 */
function whoseIs(
  state: ThreadList,
  fact: Fact
): "reader" | "another" | undefined {
  if (!MARKS.has(fact.kind) && fact.kind !== "thread.stands") return undefined
  const person = "person" in fact.payload ? fact.payload.person : undefined
  if (person === undefined || state.reader === undefined) return undefined
  return person === state.reader ? "reader" : "another"
}

/**
 * Whether `fact` may change how many of a Thread's direct sub-agents work
 * or failed, and which one works (ADR 0103, decision 10): one started, one
 * ended, or one's state changed; or what its Crew at work says, its phase
 * and count (step 4). Only the engine knows its lanes and Crews, so the
 * list is read again.
 */
function movesSubagents(fact: Fact): boolean {
  switch (fact.kind) {
    case "subagent.started":
      return fact.payload.subagent.parent === undefined
    case "subagent.changed":
      return fact.payload.state !== undefined
    case "subagent.ended":
    case "crew.started":
    case "crew.ended":
      return true
    case "crew.progressed":
      // A Crew's count moved, or the turn Claude went on with names it:
      // that turn's call says the Crew (decision 33).
      return (
        (fact.payload.agents ?? []).length > 0 ||
        fact.payload.went_on !== undefined
      )
    default:
      return false
  }
}

/**
 * The list after one fact. A new Thread joins it at the top, and a Thread
 * that heard a message, asked or ended a turn moves there; one its Person
 * deleted leaves it (ADR 0098, decision 14). Each Thread keeps its latest turn
 * that began, how many lines its latest that ended changed, its Questions
 * that wait, the start of its latest message, its Later and the Person's
 * marks, as the engine reads them. A mark moves no Thread (ADR 0096,
 * decision 6). A list the fact
 * changed stands at the fact's place in the log, which a mark the Person
 * sent waits for (`./sent.ts`); one it left as it was stays where it was.
 */
export function applyThreads(state: ThreadList, event: Event): ThreadList {
  const next = applied(state, event)
  return next === state ? state : { ...next, at: event.seq }
}

function applied(state: ThreadList, event: Event): ThreadList {
  const fact = decodeFact(event)
  // Another Person's marks, and where a Thread stands for them, are
  // theirs (#3425).
  if (!fact || whoseIs(state, fact) === "another") return state
  switch (fact.kind) {
    case "thread.started": {
      const { thread: id, title, harness = "", agent = "" } = fact.payload
      // A side chat is no Task of the list's (ADR 0209).
      if (fact.payload.side_of) return state
      if (state.tasks.some((thread) => thread.id === id)) return state
      const at = event.at
      // Its parent, the Thread whose Agent started it, is said only here
      // (ADR 0098, decision 24).
      const { parent } = fact.payload
      const started = {
        id,
        harness,
        title,
        agent,
        ...(fact.payload.plan_mode ? { plan_mode: true } : {}),
        ...(parent ? { parent } : {}),
        updated_at: at,
        asking: [],
        // One none was said of is open (ADR 0169): `thread.stands` says
        // each move after.
        stands: { stand: "open" as const },
      }
      return { ...state, tasks: [started, ...state.tasks] }
    }
    case "message.posted": {
      const message = fact.payload.text.slice(0, LISTED_MESSAGE)
      return change(state, event, (thread) => ({ ...thread, message }), true)
    }
    case "message.steered":
      // It joins the turn that runs, whose own message the row goes on
      // saying, as the engine lists it.
      return change(state, event, (thread) => thread, true)
    case "turn.started": {
      const { turn } = fact.payload
      return change(state, event, (thread) => ({
        // What failed in the turn before is no longer counted, nor the
        // Crew it went on from.
        ...without(subagentsKept(thread, true), "crew_ended"),
        latest: { turn, state: "running", began: event.at },
      }))
    }
    case "turn.ended": {
      const { turn, state: ended, reason, note, failure } = fact.payload
      const { changed_lines, into_wait } = fact.payload
      // A turn a Person took back never began, so it is no one's latest.
      if (ended === "withdrawn") return state
      return change(
        state,
        event,
        (thread) => {
          // Nor is one stopped as it waited, but where the Thread has no other.
          const { latest } = thread
          if (ended === "stopped" && latest && latest.turn !== turn)
            return thread
          return {
            // What the turn before changed goes: this one says its own.
            ...without(subagentsKept(thread, false), "changed_lines"),
            latest: {
              turn,
              state: ended,
              began: latest?.turn === turn ? latest.began : event.at,
              ...(reason ? { reason } : {}),
              ...(note ? { note } : {}),
              ...(failure ? { failure } : {}),
              // While its Thread waits on a fact, its end calls no one
              // (ADR 0168).
              ...(into_wait ? { into_wait } : {}),
            },
            ...(changed_lines ? { changed_lines } : {}),
          }
        },
        true
      )
    }
    case "thread.renamed": {
      // A new title moves nothing: nothing happened in the Thread.
      const { title, was } = fact.payload
      return change(state, event, (thread) => ({ ...thread, title, was }))
    }
    case "thread.led": {
      // Handed on to another Arc (ADR 0227, decision 8).
      const { lead: parent } = fact.payload
      return change(state, event, (thread) => ({ ...thread, parent }))
    }
    case "thread.kind": {
      // An Arc or an ordinary Task again (ADR 0185): the row's kind only.
      const { kind: was } = fact.payload
      const kind = was === "task" ? undefined : was
      return change(state, event, (thread) => ({ ...thread, kind }))
    }
    case "thread.configured":
      return change(state, event, (thread) =>
        // Only Plan mode shows: a new model or effort changes no row.
        !fact.payload.settings.plan
          ? without(thread, "plan_mode")
          : thread.plan_mode
            ? thread
            : { ...thread, plan_mode: true }
      )
    case "thread.planned": {
      // Its Plan moves nothing either: the row only says how far it is.
      const plan = fact.payload.steps
      return change(state, event, (thread) => ({ ...thread, plan }))
    }
    case "thread.stands": {
      // Where the engine says it stands (ADR 0169): its mark is made of
      // it, and `standOf` reads it.
      // The same row when it says what the row was drawn ahead to. What
      // one who manages may do moves with it (P1-11): a reader who does
      // takes it, and nothing is read again.
      const { stands, can } = fact.payload
      return change(state, event, (thread) => {
        const now = withStands(thread, stands, can)
        return sameData(thread.stands, now.stands) &&
          sameData(thread.can, now.can)
          ? thread
          : now
      })
    }
    case "question.asked": {
      const { item, title, choices, form, plan, asker, held } = fact.payload
      // A click answers one with no form and no plan, as the engine lists
      // it (ADR 0056, decision 3); a sub-agent's says who asks, and a held
      // message who wrote and what.
      const asking = {
        item,
        title,
        ...(form === undefined && plan === undefined && choices.length > 0
          ? { choices }
          : {}),
        ...(asker ? { asker } : {}),
        ...(held ? { held } : {}),
      }
      return change(
        state,
        event,
        (thread) =>
          thread.asking.some((asking) => asking.item === item)
            ? thread
            : { ...thread, asking: [...thread.asking, asking] },
        true
      )
    }
    case "question.answered":
    case "question.closed": {
      const { item } = fact.payload
      return change(state, event, (thread) =>
        thread.asking.some((asking) => asking.item === item)
          ? {
              ...thread,
              asking: thread.asking.filter((asking) => asking.item !== item),
            }
          : thread
      )
    }
    case "thread.later": {
      const later = {
        at: event.at,
        by: event.author,
        until: fact.payload.until,
        someday: fact.payload.someday,
        resume: fact.payload.resume,
      }
      return change(state, event, (thread) =>
        ahead({ ...thread, later }, "later")
      )
    }
    case "thread.woke": {
      const woke = { at: fact.payload.at ?? event.at, by: fact.payload.by }
      return change(state, event, (thread) =>
        thread.later ? { ...thread, later: { ...thread.later, woke } } : thread
      )
    }
    case "thread.woke_seen": {
      const { seen } = fact.payload
      return change(state, event, (thread) =>
        thread.later
          ? { ...thread, later: { ...thread.later, woke_seen: seen } }
          : thread
      )
    }
    case "thread.switched": {
      // Another account of its Harness, from its next turn (ADR 0078).
      const { harness } = fact.payload
      return change(state, event, (thread) => ({ ...thread, harness }))
    }
    case "thread.seen": {
      const { turn } = fact.payload
      return change(state, event, (thread) =>
        ahead({ ...thread, seen: turn }, "seen")
      )
    }
    case "thread.unseen":
      return change(state, event, (thread) =>
        ahead(without(thread, "seen"), "unseen")
      )
    case "thread.archived": {
      // In the host's time, the event's own, as its `updated_at` is: the
      // Task's, or its reader's own (#3425).
      // Closed for everyone, it says who closed it.
      const field = archiveField(fact.payload)
      const { by } = fact.payload
      const at =
        by === undefined
          ? { at: event.at }
          : { at: event.at, by, close_id: event.source?.command }
      // An archive takes the pin off (#3205).
      return change(state, event, (thread) =>
        ahead(without({ ...thread, [field]: at }, "pinned"), "archived")
      )
    }
    case "thread.unarchived": {
      // Back from one archive, it may stay in the other until the engine
      // says where it stands.
      const field = archiveField(fact.payload)
      return change(state, event, (thread) => {
        const back = without(thread, field)
        return archiveHolds(back) ? back : ahead(back, "unarchived")
      })
    }
    // Since the event's own `at`, the host's time, as an archive is.
    case "thread.pinned":
      return change(state, event, (thread) =>
        fact.payload.pinned
          ? { ...thread, pinned: event.at }
          : without(thread, "pinned")
      )
    // Deleted, or moved to another Project, whose list has it now.
    case "thread.deleted":
    case "thread.left": {
      const { thread: id } = fact.payload
      const threads = state.tasks.filter((thread) => thread.id !== id)
      // A side chat has no list row. It still leaves with its Task,
      // and the tab needs the departure to follow its Group.
      if (
        threads.length === state.tasks.length &&
        (fact.kind === "thread.deleted" ||
          leftOf(state)?.some(
            (one) =>
              one.item === id &&
              one.to === fact.payload.to &&
              one.at === event.at
          ))
      )
        return state
      // Where it went, for the Panes that show it to follow, and when,
      // as the engine keeps it in the list (`Went.at`).
      const went: Left[] =
        fact.kind === "thread.left"
          ? [{ item: id, to: fact.payload.to, at: event.at }]
          : []
      return {
        ...state,
        tasks: threads,
        ...(went.length > 0 && { left: [...(leftOf(state) ?? []), ...went] }),
      }
    }
    default:
      return state
  }
}

/** Whether `thread`'s archive holds, the Task's or its reader's own
 * (#3425), as its host's rule has it: nothing happened in it since, by the
 * host's own times (ADR 0096, decisions 4 and 7); or it is closed for
 * everyone, which nothing new opens (#3425). */
export const archiveHolds = (thread: ListedThread) => {
  if (thread.archived?.by !== undefined) return true
  const at = archivedAt(thread)
  return at !== undefined && thread.updated_at <= at
}

/** Which archive a fact says: the Task's own, or with a `person`, its
 * reader's (#3425), as another Person's is not folded. */
const archiveField = ({ person }: { person?: unknown }) =>
  person === undefined ? "archived" : "hidden"

/** When `thread` was archived for its reader, the later of the Task's own
 * archive and theirs (#3425), as either holds when the later one does. */
export const archivedAt = ({ archived, hidden }: ListedThread) =>
  archived || hidden ? Math.max(archived?.at ?? 0, hidden?.at ?? 0) : undefined

/**
 * `thread`'s sub-agents as its turn starts (`started`) or ends, while the
 * list is not read again (ADR 0103, decision 10): a new turn counts none
 * failed; a Thread none of whose sub-agents works then works no more, so
 * the list says none. The same Thread when nothing changes.
 */
export function subagentsKept(
  thread: ListedThread,
  started: boolean
): ListedThread {
  const { subagents } = thread
  if (!subagents) return thread
  if (subagents.working === 0) return without(thread, "subagents")
  if (!started || subagents.failed === 0) return thread
  return { ...thread, subagents: { ...subagents, failed: 0 } }
}

/** `thread` with no `mark`, no lines its last turn changed, or no
 * sub-agents: the same Thread when it had none. */
export function without(
  thread: ListedThread,
  mark:
    | "seen"
    | "archived"
    | "hidden"
    | "pinned"
    | "changed_lines"
    | "subagents"
    | "plan_mode"
    | "crew_ended"
): ListedThread {
  if (thread[mark] === undefined) return thread
  const unmarked = { ...thread }
  delete unmarked[mark]
  return unmarked
}

/**
 * `thread` drawn ahead of its engine's word, as a mark of its Person's
 * moves it (ADR 0169, decision 4): the row moves under the click, on the
 * mark's way (`sent.ts`) and as its fact is heard, and the engine's
 * `thread.stands` wins a moment later: it answers each of these marks,
 * even where the Task stood. Only where the mark alone says where it
 * goes, so the row does not move twice:
 * - `later`: there, as a Later outranks the rest, working or asking on
 *   as it did (`Stands.does`);
 * - `archived`: there, unless it is put off, works or asks, which the
 *   archive does not hold;
 * - `unarchived`: open;
 * - `seen`: open, when the turn that called is the one seen. Held by its
 *   Plan or waiting on a fact, its engine says so next;
 * - `unseen`: its turn again, for what its latest turn tells (`tells`),
 *   unless it is put off, archived, works or asks.
 */
export function ahead(
  thread: ListedThread,
  mark: "archived" | "later" | "unarchived" | "seen" | "unseen"
): ListedThread {
  const { stands } = thread
  if (!stands) return thread
  const next = aheadOf(thread, stands, mark)
  return next && !sameData(next, stands) ? { ...thread, stands: next } : thread
}

type Stands = NonNullable<ListedThread["stands"]>

function aheadOf(
  thread: ListedThread,
  stands: Stands,
  mark: Parameters<typeof ahead>[1]
): Stands | undefined {
  // What it does now, as its mark says it.
  const does = markSaid(stands)
  const quiet = stands.stand === "open" || stands.stand === "waits_on"
  switch (mark) {
    case "later": {
      if (stands.stand === "later") return undefined
      const on = does === "working" || does === "asking" ? { does } : {}
      return { stand: "later", ...on }
    }
    case "archived":
      return stands.stand !== "later" && atRest({ mark: does })
        ? { stand: "archived" }
        : undefined
    case "unarchived":
      return stands.stand === "archived" ? { stand: "open" } : undefined
    case "seen":
      return (does === "done" || does === "failed") &&
        thread.seen === thread.latest?.turn
        ? { stand: "open" }
        : undefined
    case "unseen": {
      const calls = tells(thread)
      const silent = stands.calls === "held" || stands.calls === "woke"
      return calls && (quiet || silent) ? { stand: "turn", calls } : undefined
    }
  }
}

/**
 * What `thread`'s latest turn that ended tells its Person, seen or not:
 * "Mark as unread" makes it call again (ADR 0077, decision 6). One they
 * stopped tells nothing, and neither does one that went into a wait with
 * no step of its Plan waiting for them (ADR 0168, decision 1); one its
 * Harness declined tells as one done (#4733). The twin
 * of `ended` in the engine's `standing.rs`, less whether it was seen,
 * until the engine says what its Person may do with a Task (#2526).
 */
export function tells(thread: ListedThread): "done" | "failed" | undefined {
  const { latest } = thread
  // One whose Harness declined its Person's command broke nothing.
  const done = latest?.state === "done" || refusedAsAsked(latest?.failure)
  if (!done && (latest?.state === "failed" || latest?.state === "interrupted"))
    return "failed"
  if (!done) return undefined
  return latest?.into_wait && !waiting(thread.plan) ? undefined : "done"
}

/**
 * The list with the event's Thread changed by `how`; with `moves`, that
 * Thread goes to the top, changed at the event's time. The same list when
 * nothing changed.
 */
function change(
  state: ThreadList,
  event: Event,
  how: (thread: ListedThread) => ListedThread,
  moves = false
): ThreadList {
  const found = state.tasks.find((thread) => thread.id === event.subject)
  if (!found) return state
  const changed = how(found)
  if (!moves) {
    if (changed === found) return state
    const threads = state.tasks.map((t) => (t === found ? changed : t))
    return { ...state, tasks: threads }
  }
  const moved = { ...changed, updated_at: event.at }
  const others = state.tasks.filter((thread) => thread !== found)
  return { ...state, tasks: [moved, ...others] }
}

/**
 * What `agents.doing` said last of a Project's Threads at work (ADR 0099,
 * decision 11), by Thread: what its running turn does, when it last said
 * anything, whether its Harness compacts the context, and when a usage
 * limit lets it go on.
 */
export type Doings = ReadonlyMap<string, DoingNow>

/** No Thread is known to do anything. */
export const NOTHING_DOING: Doings = new Map()

/** Every field of `DoingNow`, which the stream says of a Thread whole: one
 * it gains is named here, or the types refuse it, so a Thread whose turn
 * ended never keeps it. */
const DOING = Object.keys({
  doing: true,
  stepped: true,
  compacting: true,
  limit_until: true,
  shows: true,
} satisfies Record<keyof DoingNow, true>) as (keyof DoingNow)[]

/**
 * What the Threads at work do after one piece of `agents.doing`. The
 * first piece names all of them, again after each reconnect, so any other
 * held is let go; each later one names only the Threads that changed, and
 * a Thread whose turn ended with nothing but its ID.
 */
export function heardDoing(held: Doings, piece: ThreadsDoing): Doings {
  const next = new Map(piece.all ? [] : held)
  for (const { thread, ...now } of piece.threads) {
    if (DOING.every((key) => now[key] === undefined)) next.delete(thread)
    else next.set(thread, now)
  }
  return next
}

/**
 * Hears what `project`'s Threads at work do (`agents.doing`) on `engine`,
 * the session of the machine whose Project it is, and tells `tell` all of
 * it after each piece. A reconnect hears it again from its first piece.
 * Once the engine refuses it, as one older than the stream does, or ends
 * it, no Thread is known to do anything. Returns how to stop.
 */
export function hearDoing(
  engine: Engine,
  project: ProjectId,
  tell: (doings: Doings) => void
): () => void {
  let held = NOTHING_DOING
  return engine.stream(
    project,
    "agents.doing",
    {},
    (piece) => tell((held = heardDoing(held, piece))),
    () => tell((held = NOTHING_DOING))
  )
}

/**
 * `threads` with what each one at work does, merged in as the stream says
 * it, so the list is not read again for it: what `doings` holds once the
 * stream said anything, else what the list read. Only a Thread whose
 * latest turn runs does anything, as the stream may hear a turn end before
 * or after the list does. The same list where nothing changed, and the
 * same Thread where what it does is the same.
 */
export function withDoing(
  threads: readonly ListedThread[],
  doings: Doings | undefined
): readonly ListedThread[] {
  let changed = false
  const merged = threads.map((thread) => {
    const now =
      thread.latest?.state !== "running"
        ? undefined
        : doings
          ? doings.get(thread.id)
          : thread
    const next = doingIn(thread, now)
    changed ||= next !== thread
    return next
  })
  return changed ? merged : threads
}

/** `thread` doing `now`, and nothing more of `DoingNow`'s: the same
 * Thread when it does that already. */
function doingIn(thread: ListedThread, now: DoingNow = {}): ListedThread {
  if (DOING.every((key) => sameData(thread[key], now[key]))) return thread
  const next: Record<string, unknown> = { ...thread }
  for (const key of DOING) {
    if (now[key] === undefined) delete next[key]
    else next[key] = now[key]
  }
  return next as ListedThread
}
