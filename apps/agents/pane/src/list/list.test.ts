import {
  type Engine,
  type ProjectId,
  type Refusal,
  Refused,
} from "@banda/contract"
import type {
  ListedThread,
  ThreadList,
  ThreadsDoing,
} from "@banda/contract/agents"
import { READ_AGAIN } from "@banda/ui/hooks/use-live"
import { expect, test, vi } from "vitest"
import {
  applyThreads,
  archiveHolds,
  leftOf,
  type Doings,
  hearDoing,
  readRow,
  readsAgain,
  rowOf,
  subagentsKept,
  THREADS_FILTER,
  threadsSource,
  withDoing,
} from "./list"
import { listedOf } from "./rows"
import { writersSource } from "../thread/writers"
import { agent, event, person } from "../testing"

const empty: ThreadList = { at: 0, tasks: [] }

test("Plan mode follows the setting independently of Plan steps", () => {
  const thread = "t1"
  const start = event(
    "thread.started",
    { thread, title: "Test", plan_mode: true },
    { subject: thread }
  )
  const set = (plan: boolean) =>
    event(
      "thread.configured",
      {
        thread,
        settings: { mode: "supervised", options: {}, plan },
      },
      { subject: thread }
    )
  expect(THREADS_FILTER.kinds).toContain("thread.configured")
  const on = applyThreads(empty, start)
  const off = applyThreads(on, set(false))
  const again = applyThreads(off, set(true))
  for (const state of [on, again]) {
    const row = listedOf(state.tasks[0]!, "Claude")
    expect(row.planMode).toBe(true)
    expect(row.plan).toBeUndefined()
  }
  expect(off.tasks[0]).not.toHaveProperty("plan_mode")
})

test("a new Thread joins the list once, with its Harness and Agent", () => {
  const started = event(
    "thread.started",
    { thread: "t1", title: "Hello", harness: "claude", agent: "a1" },
    { subject: "t1" }
  )
  const state = [started, started].reduce(applyThreads, empty)
  expect(state.tasks).toEqual([
    {
      id: "t1",
      harness: "claude",
      agent: "a1",
      title: "Hello",
      updated_at: started.at,
      asking: [],
      stands: { stand: "open" },
    },
  ])
})

test("a side chat's start puts no Task in the list (ADR 0209)", () => {
  const started = event(
    "thread.started",
    { thread: "t2", agent: "a2", title: "Side chat", side_of: "t1" },
    { subject: "t2" }
  )
  expect(applyThreads(empty, started)).toBe(empty)
})

test("a Thread from an older log names no Harness", () => {
  const started = event(
    "thread.started",
    { thread: "t1", agent: "a1", title: "Hello" },
    { subject: "t1" }
  )
  expect(applyThreads(empty, started).tasks[0].harness).toBe("")
})

test("a Thread another Agent started names its parent, as it starts (ADR 0098, decision 24)", () => {
  const started = event(
    "thread.started",
    { thread: "t2", title: "Look around", agent: "a2", parent: "t1" },
    { author: agent, subject: "t2" }
  )
  expect(applyThreads(empty, started).tasks[0].parent).toBe("t1")
  // One its Person started, or an older log's, names none.
  const own = event(
    "thread.started",
    { thread: "t3", title: "Hello", agent: "a3" },
    { subject: "t3" }
  )
  expect(applyThreads(empty, own).tasks[0]).not.toHaveProperty("parent")
})

test("a child whose parent its Person deleted still names it, and lists as before (ADR 0098, decisions 14 and 24)", () => {
  const parent = event(
    "thread.started",
    { thread: "t1", title: "Plan", agent: "a1" },
    { subject: "t1" }
  )
  const child = event(
    "thread.started",
    { thread: "t2", title: "Look around", agent: "a2", parent: "t1" },
    { author: agent, subject: "t2" }
  )
  const deleted = event(
    "thread.deleted",
    { thread: "t1" },
    { author: person, subject: "t1" }
  )
  const left = [parent, child, deleted].reduce(applyThreads, empty)
  expect(left.tasks.map((t) => t.id)).toEqual(["t2"])
  // A parent no list has now: the row carries its id as it came.
  expect(left.tasks[0].parent).toBe("t1")
  expect(listedOf(left.tasks[0], "Claude")).toMatchObject({
    id: "t2",
    parent: "t1",
  })
})

test("a Thread that hears a message moves to the top", () => {
  const state: ThreadList = {
    at: 2,
    tasks: [
      {
        id: "t2",
        agent: "a2",
        harness: "fake",
        title: "Two",
        updated_at: 2,
        asking: [],
      },
      {
        id: "t1",
        agent: "a1",
        harness: "fake",
        title: "One",
        updated_at: 1,
        asking: [],
      },
    ],
  }
  const posted = event(
    "message.posted",
    { item: "m", turn: "u", text: "again" },
    { author: person, subject: "t1" }
  )
  const moved = applyThreads(state, posted)
  expect(moved.tasks.map((t) => t.id)).toEqual(["t1", "t2"])
  expect(moved.tasks[0].message).toBe("again")
  const growing = event(
    "reply.grew",
    { item: "r", turn: "u", text: "…" },
    { subject: "t1" }
  )
  expect(applyThreads(moved, growing)).toBe(moved)
})

const one: ThreadList = {
  at: 1,
  tasks: [
    {
      id: "t1",
      agent: "a1",
      harness: "fake",
      title: "One",
      updated_at: 1,
      asking: [],
    },
  ],
}

/** `one`, below a newer Thread. */
const two: ThreadList = {
  at: 2,
  tasks: [
    {
      id: "t2",
      agent: "a2",
      harness: "",
      title: "Two",
      updated_at: 2,
      asking: [],
    },
    ...one.tasks,
  ],
}

test("a Thread keeps its latest turn that began, and how it ended", () => {
  const started = event("turn.started", { turn: "u1" }, { subject: "t1" })
  const running = applyThreads(one, started)
  expect(running.tasks[0].latest).toEqual({
    turn: "u1",
    state: "running",
    began: started.at,
  })
  expect(running.tasks[0].updated_at).toBe(1)

  const withdrawn = event(
    "turn.ended",
    { turn: "u2", state: "withdrawn" },
    { author: person, subject: "t1" }
  )
  expect(applyThreads(running, withdrawn)).toBe(running)

  // Nor did one stopped as it waited, but where the Thread has no other.
  const stopped = event(
    "turn.ended",
    { turn: "u2", state: "stopped" },
    { author: person, subject: "t1" }
  )
  expect(applyThreads(running, stopped).tasks[0].latest?.turn).toBe("u1")
  expect(applyThreads(one, stopped).tasks[0].latest?.turn).toBe("u2")

  const ended = event(
    "turn.ended",
    { turn: "u1", state: "failed", reason: "It broke.", note: "Tried twice." },
    { subject: "t1" }
  )
  const failed = applyThreads(running, ended)
  expect(failed.tasks[0].latest).toEqual({
    turn: "u1",
    state: "failed",
    began: started.at,
    reason: "It broke.",
    note: "Tried twice.",
  })
  expect(failed.tasks[0].updated_at).toBe(ended.at)
})

test("a Thread keeps how many lines its latest turn that ended changed, as that turn says it (ADR 0098, decision 8)", () => {
  const ended = (turn: string, more = {}) =>
    event("turn.ended", { turn, state: "done", ...more }, { subject: "t1" })
  const lines = { added: 38, removed: 9 }
  const edited = applyThreads(one, ended("u1", { changed_lines: lines }))
  expect(edited.tasks[0].changed_lines).toEqual(lines)

  // A new turn running keeps the one before's; one taken back changes
  // nothing.
  const started = event("turn.started", { turn: "u2" }, { subject: "t1" })
  const running = applyThreads(edited, started)
  expect(running.tasks[0].changed_lines).toEqual(lines)
  const withdrawn = ended("u3", { state: "withdrawn" })
  expect(applyThreads(running, withdrawn)).toBe(running)

  // A turn that changed no line says none, not the one before's.
  const answered = applyThreads(running, ended("u2"))
  expect(answered.tasks[0]).not.toHaveProperty("changed_lines")
})

test("a Thread's Questions ask until they are answered or closed", () => {
  const asked = (item: string) =>
    event(
      "question.asked",
      { item, turn: "u1", title: "Which?", choices: [] },
      { subject: "t1" }
    )
  const asking = [asked("q1"), asked("q2"), asked("q1")].reduce(
    applyThreads,
    one
  )
  expect(asking.tasks[0].asking).toEqual([
    { item: "q1", title: "Which?" },
    { item: "q2", title: "Which?" },
  ])

  const answered = event(
    "question.answered",
    { item: "q1", choice: "allow" },
    { author: person, subject: "t1" }
  )
  const closed = event("question.closed", { item: "q2" }, { subject: "t1" })
  const settled = [answered, closed].reduce(applyThreads, asking)
  expect(settled.tasks[0].asking).toEqual([])
  expect(applyThreads(settled, closed)).toBe(settled)

  // A sub-agent's keeps who asks; the Agent's own says no one.
  const reviewer = event(
    "question.asked",
    {
      item: "q3",
      turn: "u1",
      title: "pnpm vitest",
      choices: [],
      asker: "Reviewer",
    },
    { subject: "t1" }
  )
  expect(applyThreads(settled, reviewer).tasks[0].asking).toEqual([
    { item: "q3", title: "pnpm vitest", asker: "Reviewer" },
  ])

  // A click answers one with choices and no form: the list keeps them.
  const allow = { id: "allow", name: "Allow", allows: true, always: false }
  const choosing = event(
    "question.asked",
    { item: "q3", turn: "u1", title: "Run it?", choices: [allow] },
    { subject: "t1" }
  )
  const form = event(
    "question.asked",
    { item: "q4", turn: "u1", title: "Which?", choices: [allow], form: [] },
    { subject: "t1" }
  )
  expect([choosing, form].reduce(applyThreads, one).tasks[0].asking).toEqual([
    { item: "q3", title: "Run it?", choices: [allow] },
    { item: "q4", title: "Which?" },
  ])
})

test("a Thread that asks moves to the top, as the engine moves it (#3772)", () => {
  const asked = event(
    "question.asked",
    { item: "q1", turn: "u1", title: "Which?", choices: [], asker: "Reviewer" },
    { subject: "t1" }
  )
  const moved = applyThreads(two, asked)
  expect(moved.tasks.map((t) => t.id)).toEqual(["t1", "t2"])
  expect(moved.tasks[0].updated_at).toBe(asked.at)
})

test("a message into the turn that runs moves its Thread to the top, and the row keeps the turn's own (#3802)", () => {
  const steered = event(
    "message.steered",
    { item: "m2", turn: "u1", text: "also this" },
    { author: person, subject: "t1" }
  )
  const tasks = two.tasks.map((task) => ({ ...task, message: "do it" }))
  const moved = applyThreads({ ...two, tasks }, steered)
  expect(moved.tasks.map((t) => t.id)).toEqual(["t1", "t2"])
  expect(moved.tasks[0].updated_at).toBe(steered.at)
  expect(moved.tasks[0].message).toBe("do it")
  expect(THREADS_FILTER.kinds).toContain("message.steered")
})

test("a fact about a Thread the list does not have changes nothing", () => {
  const started = event("turn.started", { turn: "u" }, { subject: "t9" })
  expect(applyThreads(one, started)).toBe(one)
})

test("a Thread that goes back to before a message has the list read again", () => {
  const back = (thread: string) =>
    event("thread.rewound", { thread, turn: "u2" }, { subject: thread })
  expect(readsAgain(one, back("t1"))).toBe(true)
  expect(readsAgain(one, back("t2"))).toBe(false)
  // Only the engine knows the message before; the list alone keeps it.
  expect(applyThreads(one, back("t1"))).toBe(one)
})

test("an Arc's count and which Arc is main are read again, as only the engine says them; a Task's facts are applied as before (ADR 0187, decision 8)", () => {
  const [task] = one.tasks
  const arcs: ThreadList = { at: 1, tasks: [{ ...task!, kind: "arc" }] }
  const on = (kind: string, payload: object = {}, thread = "t1") =>
    event(kind, { thread, ...payload }, { subject: thread })
  // An Arc made, turned back or made main: the fact says its kind alone.
  expect(readsAgain(one, on("thread.kind", { kind: "arc" }))).toBe(true)
  expect(readsAgain(arcs, on("thread.kind", { kind: "arc" }))).toBe(true)
  expect(readsAgain(one, on("thread.kind", { kind: "arc" }, "t9"))).toBe(false)
  // A silent end leaves the turn before it to be told of.
  expect(readsAgain(one, on("turn.ended", { silent: true }))).toBe(true)
  // What may move an Arc's unread messages, or its place in the sum.
  for (const kind of [
    "turn.ended",
    "thread.seen",
    "thread.unseen",
    "thread.archived",
    "thread.unarchived",
    "thread.deleted",
  ]) {
    expect([kind, readsAgain(arcs, on(kind))]).toEqual([kind, true])
    expect([kind, readsAgain(one, on(kind))]).toEqual([kind, false])
    expect([kind, readsAgain(arcs, on(kind, {}, "t9"))]).toEqual([kind, false])
  }
  // The Person's own message and a turn's start are followed by the list
  // itself: the turn's end reads the count.
  for (const kind of ["message.posted", "turn.started"])
    expect([kind, readsAgain(arcs, on(kind, { turn: "u1" }))]).toEqual([
      kind,
      false,
    ])
})

test("a Thread that waits on a fact, or no longer, has the list read again, and a turn's end says it went into a wait (ADR 0168)", () => {
  const on = { source: "pulls", subject: "https://github.com/o/r/pull/7" }
  const waits = (kind: "wait.set" | "wait.ended", thread: string) =>
    event(kind, on, { subject: thread })
  // Only the engine keeps what it waits on, and the label it shows.
  expect(readsAgain(one, waits("wait.set", "t1"))).toBe(true)
  expect(readsAgain(one, waits("wait.ended", "t1"))).toBe(true)
  expect(readsAgain(one, waits("wait.set", "t2"))).toBe(false)
  const ended = event(
    "turn.ended",
    { turn: "u1", state: "done", into_wait: true },
    { subject: "t1" }
  )
  expect(applyThreads(one, ended).tasks[0]!.latest?.into_wait).toBe(true)
})

test("a waiting message changed, taken back or put in a turn of its own has its Thread's row read again (#3820)", () => {
  const on = (kind: string, payload: object, subject = "t1") =>
    event(kind, payload, { author: person, subject })
  const edited = { item: "m1", text: "fix the test" }
  const queued = { turn: "u2", message: "m1" }
  const withdrawn = { turn: "u2", state: "withdrawn" }
  for (const [kind, payload] of [
    ["message.edited", edited],
    ["turn.queued", queued],
    ["turn.ended", withdrawn],
  ] as const) {
    const heard = on(kind, payload)
    expect([kind, readsAgain(one, heard)]).toEqual([kind, true])
    expect([kind, rowOf(heard)]).toEqual([kind, "t1"])
    expect([kind, readsAgain(one, on(kind, payload, "t9"))]).toEqual([
      kind,
      false,
    ])
    expect(THREADS_FILTER.kinds).toContain(kind)
  }
  // A turn that ran and ended, the list follows by itself.
  expect(readsAgain(one, on("turn.ended", { turn: "u1", state: "done" }))).toBe(
    false
  )
  // Nor does a turn its own Agent's notice opened, or one a restart cut.
  const own = event("turn.queued", queued, {
    author: { kind: "agent", id: "a1" },
    subject: "t1",
  })
  expect(readsAgain(one, own)).toBe(false)
})

test("a Thread its Person deleted leaves the list, wherever it stood (ADR 0098, decision 14)", () => {
  const deleted = (thread: string) =>
    event("thread.deleted", { thread }, { author: person, subject: thread })
  const gone = deleted("t2")
  const left = applyThreads(two, gone)
  expect(left.tasks.map((t) => t.id)).toEqual(["t1"])
  expect(left.at).toBe(gone.seq)
  // The list drops it by itself, with nothing to read again; one it does
  // not have changes nothing.
  expect(readsAgain(two, gone)).toBe(false)
  expect(applyThreads(left, deleted("t2"))).toBe(left)
  expect(applyThreads(one, deleted("t9"))).toBe(one)
  expect(THREADS_FILTER.kinds).toContain("thread.deleted")
})

test("the Person's marks follow their facts, and move no Thread (ADR 0096)", () => {
  const mark = (kind: string, payload: object = {}) =>
    event(kind, { thread: "t1", ...payload }, { author: person, subject: "t1" })
  const seen = applyThreads(two, mark("thread.seen", { turn: "u1" }))
  expect(seen.tasks.map((t) => t.id)).toEqual(["t2", "t1"])
  expect(seen.tasks[1]).toMatchObject({ seen: "u1", updated_at: 1 })
  const later = applyThreads(seen, mark("thread.seen", { turn: "u2" }))
  expect(later.tasks[1].seen).toBe("u2")
  const unseen = applyThreads(later, mark("thread.unseen"))
  expect(unseen.tasks[1]).not.toHaveProperty("seen")
  // Nothing to take off: the same list.
  expect(applyThreads(unseen, mark("thread.unseen"))).toBe(unseen)

  // Archived in the host's time, the event's own.
  const put = mark("thread.archived")
  const archived = applyThreads(two, put)
  expect(archived.tasks.map((t) => t.id)).toEqual(["t2", "t1"])
  expect(archived.tasks[1]).toMatchObject({
    archived: { at: put.at },
    updated_at: 1,
  })
  const back = applyThreads(archived, mark("thread.unarchived"))
  expect(back.tasks[1]).not.toHaveProperty("archived")
  expect(applyThreads(back, mark("thread.unarchived"))).toBe(back)

  // Pinned in the host's time too, and taken off (#3205).
  const pinning = mark("thread.pinned", { pinned: true })
  const pinned = applyThreads(two, pinning)
  expect(pinned.tasks.map((t) => t.id)).toEqual(["t2", "t1"])
  expect(pinned.tasks[1]).toMatchObject({ pinned: pinning.at, updated_at: 1 })
  const unpinned = applyThreads(
    pinned,
    mark("thread.pinned", { pinned: false })
  )
  expect(unpinned.tasks[1]).not.toHaveProperty("pinned")
  // An archive takes it off too.
  const away = applyThreads(pinned, mark("thread.archived"))
  expect(away.tasks[1]).not.toHaveProperty("pinned")

  // The list hears each of them.
  expect(THREADS_FILTER.kinds).toEqual(
    expect.arrayContaining([
      "thread.seen",
      "thread.unseen",
      "thread.archived",
      "thread.unarchived",
      "thread.pinned",
      "marks.moved",
    ])
  )
})

test("a window that moved its marks has every list read again", () => {
  const moved = event("marks.moved", {}, { author: person, subject: "p1" })
  expect(readsAgain(one, moved)).toBe(true)
  expect(readsAgain({ at: 0, tasks: [] }, moved)).toBe(true)
  expect(applyThreads(one, moved)).toBe(one)
})

test("a Thread moved to another Project leaves this list, and the other reads itself again (ADR 0098)", () => {
  const left = (thread: string) =>
    event(
      "thread.left",
      { thread, to: "p2" },
      { author: person, subject: thread }
    )
  const out = left("t1")
  const gone = applyThreads(two, out)
  expect(gone.tasks.map((t) => t.id)).toEqual(["t2"])
  expect(gone.at).toBe(out.seq)
  // A repeated departure changes nothing. A hidden tab has no row,
  // but its first departure must still reach the window.
  expect(applyThreads(gone, out)).toBe(gone)
  const tab = left("side")
  const side = applyThreads(two, tab)
  expect(side.tasks).toEqual(two.tasks)
  expect(leftOf(side)).toEqual([{ item: "side", to: "p2", at: tab.at }])
  expect(leftOf(applyThreads(side, out))).toEqual([
    { item: "side", to: "p2", at: tab.at },
    { item: "t1", to: "p2", at: out.at },
  ])
  expect(
    leftOf(applyThreads(side, { ...tab, at: tab.at + 1, seq: tab.seq + 1 }))
  ).toHaveLength(2)
  // Where each went is said once, for its Panes to follow (ADR 0150,
  // decision 7), and when, as the engine's list says it again: the list
  // only grows, and what it held stays the same.
  expect(leftOf(two)).toBeUndefined()
  expect(leftOf(gone)).toEqual([{ item: "t1", to: "p2", at: out.at }])
  const next = left("t2")
  const both = leftOf(applyThreads(gone, next))
  expect(both).toEqual([
    { item: "t1", to: "p2", at: out.at },
    { item: "t2", to: "p2", at: next.at },
  ])
  expect(both?.[0]).toBe(leftOf(gone)?.[0])
  const came = event(
    "thread.arrived",
    { thread: "t3", from: "p1" },
    { author: person, subject: "t3" }
  )
  expect(readsAgain(two, came)).toBe(true)
  expect(readsAgain(empty, came)).toBe(true)
  expect(THREADS_FILTER.kinds).toEqual(
    expect.arrayContaining(["thread.left", "thread.arrived"])
  )
})

test("a live Later keeps the failed turn that goes again on waking (#5101)", () => {
  const off = event(
    "thread.later",
    { thread: "t1", until: 5000, resume: "u1" },
    { author: person, subject: "t1" }
  )
  const asleep = applyThreads(one, off)
  expect(asleep.tasks[0].later?.resume).toBe("u1")
})

test("a Thread keeps its latest Later, and what woke it", () => {
  const later = event(
    "thread.later",
    { thread: "t1", until: 5000 },
    { author: person, subject: "t1" }
  )
  const asleep = applyThreads(one, later)
  expect(asleep.tasks[0].later).toEqual({
    at: later.at,
    by: person,
    until: 5000,
  })
  expect(asleep.tasks[0].updated_at).toBe(one.tasks[0].updated_at)

  const woke = event(
    "thread.woke",
    { thread: "t1", by: "question" },
    { subject: "t1" }
  )
  const awake = applyThreads(asleep, woke)
  expect(awake.tasks[0].later?.woke).toEqual({
    at: woke.at,
    by: "question",
  })

  // Until done, it names no time; a new Later leaves the old waking.
  const again = event(
    "thread.later",
    { thread: "t1" },
    { author: agent, subject: "t1" }
  )
  expect(applyThreads(awake, again).tasks[0].later).toEqual({
    at: again.at,
    by: agent,
  })

  // What its Person saw of it waking is its host's mark, and moves nothing.
  const seen = event(
    "thread.woke_seen",
    { thread: "t1", seen: "seen" },
    { author: person, subject: "t1" }
  )
  const looked = applyThreads(awake, seen)
  expect(looked.tasks[0].later?.woke_seen).toBe("seen")
  expect(looked.tasks[0].updated_at).toBe(awake.tasks[0].updated_at)
  expect(
    applyThreads(one, seen).tasks[0].later,
    "no Later, nothing to see"
  ).toBeUndefined()
})

test("a renamed Thread takes its new title and keeps the one before, where it stands", () => {
  const renamed = event(
    "thread.renamed",
    { thread: "t1", title: "Fix the list", was: "One" },
    { author: person, subject: "t1" }
  )
  const state = applyThreads(two, renamed)
  expect(state.tasks.map((t) => t.id)).toEqual(["t2", "t1"])
  expect(state.tasks[1]).toMatchObject({
    title: "Fix the list",
    was: "One",
    updated_at: one.tasks[0].updated_at,
  })
})

test("a Thread whose Agent keeps its Plan lists it, where it stands", () => {
  const steps = [
    { text: "Write the ADR", state: "done" },
    { text: "Amend it", state: "waits", needs: "Read #1" },
  ]
  const planned = event(
    "thread.planned",
    { thread: "t1", steps },
    { subject: "t1" }
  )
  const state = applyThreads(two, planned)
  expect(state.tasks.map((t) => t.id)).toEqual(["t2", "t1"])
  expect(state.tasks[1]).toMatchObject({
    plan: steps,
    updated_at: one.tasks[0].updated_at,
  })
})

test("a Thread that moves to another account lists it, and keeps its place", () => {
  const started = event(
    "thread.started",
    { thread: "t1", title: "a", harness: "claude-a" },
    { subject: "t1" }
  )
  const other = event(
    "thread.started",
    { thread: "t2", title: "b", harness: "codex" },
    { subject: "t2" }
  )
  const moved = event(
    "thread.switched",
    { thread: "t1", harness: "claude-b", was: "claude-a" },
    { subject: "t1" }
  )
  const list = [started, other, moved].reduce(applyThreads, {
    at: 0,
    tasks: [],
  })
  expect(list.tasks.map((t) => [t.id, t.harness])).toEqual([
    ["t2", "codex"],
    ["t1", "claude-b"],
  ])
})

/**
 * An engine whose `agents.tasks` lists `list` and counts each read, and
 * whose `agents.doing` says what a test gives it: a reconnect hears the
 * stream again, so its first piece then names all at work anew.
 */
function doingEngine(list: ThreadList) {
  const reads: string[] = []
  const heard: { project: string; method: string }[] = []
  let say: (piece: ThreadsDoing) => void = () => {}
  let end: (refusal?: Refusal) => void = () => {}
  const engine = {
    call: async (method: string) => {
      reads.push(method)
      return list
    },
    stream: (
      project: string,
      method: string,
      _params: object,
      onPiece: (piece: ThreadsDoing) => void,
      onEnd: (refusal?: Refusal) => void
    ) => {
      heard.push({ project, method })
      say = onPiece
      end = onEnd
      return () => {}
    },
  } as unknown as Engine
  return {
    engine,
    reads,
    heard,
    say: (piece: ThreadsDoing) => say(piece),
    end: (refusal?: Refusal) => end(refusal),
  }
}

/** Two Threads at work, and one whose turn ended. */
const atWork: ThreadList = {
  at: 3,
  tasks: (["t1", "t2", "t3"] as const).map((id): ListedThread => ({
    id,
    agent: `a-${id}`,
    harness: "fake",
    title: id,
    updated_at: 1,
    asking: [],
    latest: {
      turn: `u-${id}`,
      state: id === "t3" ? "done" : "running",
      began: 1,
    },
  })),
}

/** What `list`'s Threads do as the window lists them, by Thread. */
const doingOf = (threads: readonly ListedThread[]) =>
  Object.fromEntries(
    threads.map(({ id, doing, stepped, compacting, limit_until }) => [
      id,
      { doing, stepped, compacting, limit_until },
    ])
  )

test("what a Thread at work does merges into the list as agents.doing says it, and the list is not read again (ADR 0099, decision 11)", async () => {
  const project = "p1" as ProjectId
  const { engine, reads, heard, say } = doingEngine(atWork)
  const list = await threadsSource(engine, project).read()
  let doings: Doings | undefined
  hearDoing(engine, project, (now) => (doings = now))
  expect(heard).toEqual([{ project, method: "agents.doing" }])
  // Nothing said yet: the list stands as it was read.
  expect(withDoing(list.tasks, doings)).toBe(list.tasks)

  const execute = { what: "execute" as const, title: "pnpm test", since: 4 }
  say({
    all: true,
    threads: [
      { thread: "t1", doing: execute, stepped: 4 },
      { thread: "t2", stepped: 2 },
    ],
  })
  const first = withDoing(list.tasks, doings)
  expect(doingOf(first)).toEqual({
    t1: { doing: execute, stepped: 4 },
    t2: { stepped: 2 },
    t3: {},
  })

  // A delta names only the Thread that changed; the others keep theirs.
  const think = { what: "think" as const, since: 6 }
  say({
    all: false,
    threads: [{ thread: "t1", doing: think, stepped: 6, compacting: true }],
  })
  const second = withDoing(list.tasks, doings)
  expect(doingOf(second)).toEqual({
    t1: { doing: think, stepped: 6, compacting: true },
    t2: { stepped: 2 },
    t3: {},
  })
  expect(withDoing(second, doings), "said already: the same list").toBe(second)

  // Its turn ended: it does nothing, and nothing of before stays.
  say({ all: false, threads: [{ thread: "t1" }] })
  const ended = withDoing(second, doings)
  expect(doingOf(ended).t1).toEqual({})
  expect(ended[0]).not.toHaveProperty("compacting")

  expect(reads, "the stream never reads the list again").toEqual([
    "agents.tasks",
  ])
})

test("a reconnect takes what agents.doing says anew: a Thread it no longer names does nothing", () => {
  const { engine, say, end } = doingEngine(atWork)
  let doings: Doings | undefined
  hearDoing(engine, "p1" as ProjectId, (now) => (doings = now))
  const limit = { what: "other" as const, since: 2 }
  say({
    all: true,
    threads: [
      { thread: "t1", doing: limit, stepped: 2, limit_until: 9000 },
      { thread: "t2", stepped: 2 },
    ],
  })
  // The connection broke and came back: the stream is heard from its
  // start, which names every Thread at work.
  say({ all: true, threads: [{ thread: "t2", stepped: 8 }] })
  expect(doingOf(withDoing(atWork.tasks, doings))).toEqual({
    t1: {},
    t2: { stepped: 8 },
    t3: {},
  })

  // A Thread whose latest turn ended does nothing, whichever the window
  // hears first: the stream's end of it or the list's.
  say({ all: false, threads: [{ thread: "t3", stepped: 9 }] })
  expect(doingOf(withDoing(atWork.tasks, doings)).t3).toEqual({})

  // An engine that ends the stream, or refuses it as an older one does,
  // leaves no Thread known to do anything: not even what the list read.
  const read = atWork.tasks.map((thread) =>
    thread.latest?.state === "running" ? { ...thread, stepped: 1 } : thread
  )
  end({ code: "invalid", message: 'There is no method "agents.doing".' })
  expect(doingOf(withDoing(read, doings))).toEqual({ t1: {}, t2: {}, t3: {} })
  expect(withDoing(read, undefined), "before the stream says anything").toBe(
    read
  )
})

test("a sub-agent that starts, changes state or ends has the list read again, as only the engine counts them (ADR 0103, decision 10)", () => {
  const lane = (parent?: string) => ({
    id: "s1",
    turn: "u1",
    ...(parent ? { parent } : {}),
    title: "Review it",
    state: "running" as const,
    can_stop: false,
    started: 1,
  })
  const started = (thread: string, parent?: string) =>
    event(
      "subagent.started",
      { item: "i1", subagent: lane(parent) },
      { subject: thread }
    )
  expect(readsAgain(one, started("t1"))).toBe(true)
  expect(readsAgain(one, started("t2"))).toBe(false)
  // One its sub-agent started is not the Thread's to count.
  expect(readsAgain(one, started("t1", "s0"))).toBe(false)
  const changed = (more: object) =>
    event("subagent.changed", { subagent: "s1", ...more }, { subject: "t1" })
  expect(readsAgain(one, changed({ state: "failed" }))).toBe(true)
  expect(readsAgain(one, changed({ title: "Review the schema" }))).toBe(false)
  const ended = event(
    "subagent.ended",
    { subagent: "s1", turn: "u1", state: "done", ended: 2 },
    { subject: "t1" }
  )
  expect(readsAgain(one, ended)).toBe(true)
})

test("a turn's start counts none failed before it, and its end with none at work lists no sub-agents (ADR 0103, decision 10)", () => {
  const listed = (working: number, failed: number): ListedThread => ({
    ...one.tasks[0],
    latest: { turn: "u1", state: "running", began: 1 },
    subagents: { working, failed },
  })
  expect(subagentsKept(listed(1, 1), true).subagents).toEqual({
    working: 1,
    failed: 0,
  })
  expect(subagentsKept(listed(0, 1), true).subagents).toBeUndefined()
  const kept = listed(2, 1)
  expect(subagentsKept(kept, false)).toBe(kept)
  expect(subagentsKept(listed(0, 1), false).subagents).toBeUndefined()

  const list = { ...one, tasks: [listed(0, 1)] }
  const ends = event(
    "turn.ended",
    { turn: "u1", state: "done" },
    { subject: "t1" }
  )
  expect(applyThreads(list, ends).tasks[0].subagents).toBeUndefined()
  const after = { ...one, tasks: [listed(1, 0)] }
  expect(applyThreads(after, ends).tasks[0].subagents).toEqual({
    working: 1,
    failed: 0,
  })
})

test("a list read says the Tasks that left before it, as the engine kept them, for a window closed then (ADR 0150, decision 7)", async () => {
  const went = [{ thread: "t9", to: "p2" }]
  const call = vi.fn(async () => ({ at: 4, tasks: [], went }))
  const engine = { call } as unknown as Engine
  const read = await threadsSource(engine, "p1" as ProjectId).read()
  expect(leftOf(read)).toEqual([{ item: "t9", to: "p2" }])
  call.mockResolvedValueOnce({ at: 5, tasks: [] } as never)
  expect(leftOf(await threadsSource(engine, "p1" as ProjectId).read())).toBe(
    undefined
  )
})

test("the list keeps where the engine says a Task stands, and a mark of its Person's draws it ahead (ADR 0169)", () => {
  const about = (kind: string, payload: object = {}) =>
    event(kind, { thread: "t1", ...payload }, { author: person, subject: "t1" })
  const latest = { turn: "u1", state: "done", began: 1 } as const
  const ended = {
    ...two,
    tasks: two.tasks.map((t) => (t.id === "t1" ? { ...t, latest } : t)),
  }
  const stands = { stand: "turn", calls: "done" }
  const said = applyThreads(ended, about("thread.stands", { stands }))
  expect(said.tasks.map((t) => t.id)).toEqual(["t2", "t1"])
  expect(said.tasks[1]).toMatchObject({ stands, updated_at: 1 })
  // A mark of the Person's that alone says where the Task goes moves the
  // row at once (decision 4), and the engine's word wins a moment on.
  for (const [kind, payload, stand] of [
    ["thread.seen", { turn: "u1" }, "open"],
    ["thread.archived", {}, "archived"],
    ["thread.later", { until: 9, someday: false }, "later"],
  ] as const) {
    const marked = applyThreads(said, about(kind, payload))
    expect(marked.tasks[1].stands, kind).toEqual({ stand })
    const again = { stand: "turn", calls: "held" }
    const told = applyThreads(marked, about("thread.stands", { stands: again }))
    expect(told.tasks[1].stands, kind).toEqual(again)
  }
  // Put off while it works or asks, it does so on, asleep.
  for (const [was, does] of [
    [{ stand: "working" }, "working"],
    [{ stand: "turn", calls: "asking" }, "asking"],
  ] as const) {
    const at = applyThreads(ended, about("thread.stands", { stands: was }))
    const off = applyThreads(at, about("thread.later", { someday: true }))
    expect(off.tasks[1].stands, does).toEqual({ stand: "later", does })
  }
  // Back out of the archive it is open; seen of another turn than the
  // one that called, it waits for the engine's word.
  const archived = applyThreads(said, about("thread.archived"))
  const back = applyThreads(archived, about("thread.unarchived"))
  expect(back.tasks[1].stands).toEqual({ stand: "open" })
  const other = applyThreads(said, about("thread.seen", { turn: "u0" }))
  expect(other.tasks[1].stands).toEqual(stands)
  // Marked unread, what its latest turn tells calls again.
  const open = applyThreads(said, about("thread.seen", { turn: "u1" }))
  const unread = applyThreads(open, about("thread.unseen"))
  expect(unread.tasks[1].stands).toEqual(stands)
  // The archive holds nothing that works, asks or is put off: the engine
  // says such a Task again only when it moves, so the row stays.
  for (const held of [
    { stand: "working" },
    { stand: "turn", calls: "asking" },
    { stand: "later" },
  ]) {
    const at = applyThreads(ended, about("thread.stands", { stands: held }))
    const kept = applyThreads(at, about("thread.archived"))
    expect(kept.tasks[1].stands, held.stand).toEqual(held)
  }
  // What its Agent does leaves it: the engine says the move a moment on.
  const renamed = about("thread.renamed", { title: "One, again", was: "One" })
  expect(applyThreads(said, renamed).tasks[1].stands).toEqual(stands)
  expect(THREADS_FILTER.kinds).toContain("thread.stands")
})

/** An engine whose `agents.tasks {task}` answers `answer`, and says what
 * it was asked. */
function rowEngine(answer: () => Promise<ThreadList>) {
  const asked: object[] = []
  const engine = {
    call: async (_method: string, params: object) => {
      asked.push(params)
      return answer()
    },
  } as unknown as Engine
  return { engine, asked }
}

const row = (id: string, updated_at: number): ListedThread => ({
  id,
  agent: "a",
  harness: "fake",
  title: id,
  updated_at,
  asking: [],
})

const three: ThreadList = {
  at: 5,
  tasks: [row("t3", 30), row("t2", 20), row("t1", 10)],
  arcs: { unread: 1, of: [] },
}

test("a fact the list cannot tell reads one Task's row, and the list whole only where more than that row may change", () => {
  const on = (kind: string, payload: object = {}, subject = "t1") =>
    event(kind, { thread: subject, ...payload }, { subject })
  expect(rowOf(on("wait.set"))).toBe("t1")
  expect(rowOf(on("turn.ended", { turn: "u1", state: "done" }))).toBe("t1")
  expect(rowOf(on("thread.kind", { kind: "arc" }))).toBe("t1")
  // A rewind names its Task in its payload.
  expect(
    rowOf(event("thread.rewound", { thread: "t2" }, { subject: "x" }))
  ).toBe("t2")
  for (const kind of [
    "marks.moved",
    "thread.arrived",
    "thread.renamed",
    "thread.deleted",
  ])
    expect([kind, rowOf(on(kind))]).toEqual([kind, undefined])
})

test("a Thread's own row is read again as it becomes an Arc or hears other Projects, in the list its writers come from; another's is followed (#3912)", () => {
  const { engine } = rowEngine(async () => ({ at: 9, tasks: [] }))
  const source = writersSource(engine, "p" as ProjectId, "t1")
  const became = (thread: string) =>
    source.apply(
      three,
      event("thread.kind", { thread, kind: "arc" }, { subject: thread })
    )
  expect(became("t1")).not.toHaveProperty("tasks")
  expect(became("t2")).toHaveProperty("tasks")
})

test("another Person closes this Task: the dock reads the reader's own right to reopen it (#3425)", () => {
  const { engine } = rowEngine(async () => ({ at: 9, tasks: [] }))
  const source = writersSource(engine, "p" as ProjectId, "t1")
  const state = { ...three, rows: true, reader: "me" }
  const stands = (subject: string) =>
    source.apply(
      state,
      event(
        "thread.stands",
        { thread: subject, person: "anna", stands: { stand: "archived" } },
        { subject }
      )
    )
  expect(stands("t1")).not.toHaveProperty("tasks")
  expect(stands("t2")).toBe(state)
})

test("a row read again takes its place by its time, then its ID, the latest first, with the Arcs' sum beside it", async () => {
  const arcs = { unread: 4, of: ["t1"] }
  const moved = { ...row("t1", 25), title: "moved" }
  const { engine, asked } = rowEngine(async () => ({
    at: 9,
    tasks: [moved],
    arcs,
  }))
  const how = await readRow(engine, "p" as ProjectId, "t1", 7)
  expect(asked).toEqual([{ task: "t1" }])
  const next = how.view(three)
  expect(next.tasks.map((t) => t.id)).toEqual(["t3", "t1", "t2"])
  expect(next.tasks[1]).toBe(moved)
  expect(next.arcs).toBe(arcs)
  expect(next.at).toBe(9)
  // The row holds the facts of its Task the read came after, not
  // another's, nor those after it.
  const of = (subject: string) =>
    event("turn.started", { turn: "u" }, { subject })
  const [before, other] = [of("t1"), of("t2")]
  expect(how.covers({ ...before, seq: 8 })).toBe(true)
  expect(how.covers({ ...other, seq: 8 })).toBe(false)
  expect(how.covers({ ...before, seq: 10 })).toBe(false)
  // At the same time, the greater ID goes first, as the engine orders.
  const tied = await readRow(
    rowEngine(async () => ({ at: 9, tasks: [row("t9", 20)] })).engine,
    "p" as ProjectId,
    "t9",
    7
  )
  expect(tied.view(three).tasks.map((t) => t.id)).toEqual([
    "t3",
    "t9",
    "t2",
    "t1",
  ])
  expect(tied.view(three).arcs).toBe(three.arcs)
})

test("a Task the engine reads no row of leaves the list, and nothing else is read", async () => {
  const { engine, asked } = rowEngine(async () => ({ at: 9, tasks: [] }))
  const how = await readRow(engine, "p" as ProjectId, "t2", 7)
  expect(asked).toHaveLength(1)
  const next = how.view(three)
  expect(next.tasks.map((t) => t.id)).toEqual(["t3", "t1"])
  expect(next.arcs).toBe(three.arcs)
})

test("an engine from before, which lists them all for `task`, or a refusal, has the list read whole", async () => {
  const before = rowEngine(async () => three)
  await expect(
    readRow(before.engine, "p" as ProjectId, "t1", 7)
  ).rejects.toThrow()
  const refused = rowEngine(async () => {
    throw new Refused({ code: "not_found", message: "No such Project." })
  })
  await expect(
    readRow(refused.engine, "p" as ProjectId, "t1", 7)
  ).rejects.toBeInstanceOf(Refused)
})

test("the source reads one row where it can, and the list whole where it must", () => {
  const source = threadsSource(
    rowEngine(async () => one).engine,
    "p" as ProjectId
  )
  const waits = event("wait.set", { thread: "t1" }, { subject: "t1" })
  const part = source.apply(one, waits)
  expect(typeof part === "object" && part !== null && !("tasks" in part)).toBe(
    true
  )
  const moved = event("marks.moved", { marks: [] }, { subject: "t1" })
  expect(source.apply(one, moved)).toBe(READ_AGAIN)
  const posted = event("message.posted", { text: "hi" }, { subject: "t1" })
  expect(source.apply(one, posted)).toEqual(applyThreads(one, posted))
})

/** `one`, read for the Person `p` (#3425). */
const read: ThreadList = { ...one, reader: "p" }
const of = (kind: string, payload: object) =>
  event(kind, { thread: "t1", ...payload }, { author: person, subject: "t1" })
const marks = [
  ["thread.seen", { turn: "u1" }],
  ["thread.unseen", {}],
  ["thread.later", { until: 9, someday: false }],
  ["thread.woke", { by: "message" }],
  ["thread.woke_seen", { seen: "seen" }],
  ["thread.pinned", { pinned: true }],
] as const

test("another Person's mark leaves the list as it was, and reads nothing (#3425)", () => {
  const source = threadsSource(
    rowEngine(async () => read).engine,
    "p" as ProjectId
  )
  for (const [kind, payload] of marks) {
    const theirs = of(kind, { ...payload, person: "q" })
    expect(readsAgain(read, theirs), kind).toBe(false)
    expect(applyThreads(read, theirs), kind).toBe(read)
    expect(source.apply(read, theirs), kind).toBe(read)
  }
})

test("the reader's own mark folds as one that names no Person, and reads nothing (#3425)", async () => {
  const { engine, asked } = rowEngine(async () => ({
    at: 9,
    tasks: [{ ...one.tasks[0], pinned: 4 }],
  }))
  const source = threadsSource(engine, "p" as ProjectId)
  for (const [kind, payload] of marks) {
    const own = of(kind, { ...payload, person: "p" })
    const before = of(kind, payload)
    expect(readsAgain(read, own), kind).toBe(false)
    expect(source.apply(read, own), kind).toEqual(applyThreads(read, own))
    expect(applyThreads(read, own).tasks, kind).toEqual(
      applyThreads(read, { ...before, at: own.at }).tasks
    )
  }
  expect(asked).toEqual([])
  // The row read again is the engine's, in its place, and the reader stays.
  const how = await readRow(engine, "p" as ProjectId, "t1", 7)
  expect(asked).toEqual([{ task: "t1" }])
  const next = how.view(read)
  expect(next.tasks[0].pinned).toBe(4)
  expect(next.reader).toBe("p")
  // A list from an engine before, which names no reader, folds them all.
  const pinned = of("thread.pinned", { pinned: true, person: "q" })
  expect(readsAgain(one, pinned)).toBe(false)
  expect(applyThreads(one, pinned).tasks[0].pinned).toBe(pinned.at)
})

test("a Task closed for everyone folds who closed it, and stays archived whatever comes after (#3425)", () => {
  const closed = of("thread.archived", { by: "p" })
  const task = applyThreads(read, {
    ...closed,
    source: { by: "call", command: "one" },
  }).tasks[0]
  expect(task.archived).toEqual({ at: closed.at, by: "p", close_id: "one" })
  expect(listedOf(task, "").closeId).toBe("one")
  expect(applyThreads(read, closed).tasks[0].archived?.by).toBe("p")
  expect(archiveHolds({ ...task, updated_at: closed.at + 1 })).toBe(true)
  const archived = applyThreads(read, of("thread.archived", {})).tasks[0]
  const later = { ...archived, updated_at: (archived.archived?.at ?? 0) + 1 }
  expect(archiveHolds(later)).toBe(false)
})

test("an archive for its reader alone folds as hidden, the Task's as archived, and another Person's not at all (#3425)", () => {
  const archive = (person?: string) =>
    of("thread.archived", person === undefined ? {} : { person })
  const [mine, everyone] = [archive("p"), archive()]
  const own = applyThreads(read, mine).tasks[0]
  expect(own.hidden).toEqual({ at: mine.at })
  expect(own.archived).toBeUndefined()
  expect(archiveHolds(own)).toBe(true)
  const shared = applyThreads(read, everyone).tasks[0]
  expect(shared.archived).toEqual({ at: everyone.at })
  expect(shared.hidden).toBeUndefined()
  expect(readsAgain(read, archive("q"))).toBe(false)
  expect(applyThreads(read, archive("q"))).toBe(read)
  // Brought back by the reader: their own goes, the Task's stays.
  const both = { ...read, tasks: [{ ...own, archived: { at: 1 } }] }
  const back = of("thread.unarchived", { person: "p" })
  const after = applyThreads(both, back).tasks[0]
  expect(after.hidden).toBeUndefined()
  expect(after.archived).toEqual({ at: 1 })
})

test("where a Task stands for another Person reads its row again; for the reader, or none named, it folds (#3425)", () => {
  const source = threadsSource(
    rowEngine(async () => read).engine,
    "p" as ProjectId
  )
  const stands = { stand: "turn", calls: "done" }
  const theirs = of("thread.stands", { stands, person: "q" })
  expect(readsAgain(read, theirs)).toBe(true)
  expect(applyThreads(read, theirs)).toBe(read)
  expect(source.apply(read, theirs)).not.toHaveProperty("tasks")
  for (const person of ["p", undefined]) {
    const own = of("thread.stands", { stands, person })
    expect(readsAgain(read, own), person).toBe(false)
    expect(source.apply(read, own), person).toEqual(applyThreads(read, own))
    expect(applyThreads(read, own).tasks[0].stands, person).toEqual(stands)
  }
  // A Task not in the list reads nothing.
  const elsewhere = event(
    "thread.stands",
    { thread: "t9", stands, person: "q" },
    { subject: "t9" }
  )
  expect(readsAgain(read, elsewhere)).toBe(false)
})

test("where a Task stands says what one who manages may do with it, which the row takes where its reader does, and reads nothing again (P1-11)", () => {
  const rest = { archive: true, delete: false, pin: true }
  const works = { archive: false, delete: false, pin: true }
  const none = { archive: false, delete: false, pin: false }
  const stands = { stand: "working" } as const
  const told = of("thread.stands", { stands, person: "p", can: works })
  const rowOf = (list: ThreadList) => list.tasks.find((one) => one.id === "t1")
  for (const [can, manages, then] of [
    [rest, true, works],
    [none, false, none],
  ] as const) {
    const tasks = read.tasks.map((one) => ({ ...one, can, manages }))
    const said = { ...read, tasks }
    expect(readsAgain(said, told)).toBe(false)
    expect(rowOf(applyThreads(said, told))?.can).toEqual(then)
  }
})

/** `three`, from an engine that says each row whole (P4-5), read for the
 * Person `p`, whose own parts of `t1` it holds. */
const rows: ThreadList = {
  ...three,
  rows: true,
  reader: "p",
  tasks: [
    row("t3", 30),
    row("t2", 20),
    {
      ...row("t1", 10),
      seen: "u1",
      pinned: 4,
      stands: { stand: "open" },
      doing: { what: "think", since: 1 },
    },
  ],
}
const isPart = (next: unknown) =>
  typeof next === "object" && next !== null && !("tasks" in next)

test("a row said whole is put in place with its reader's own parts kept, and no other fact changes the list (P4-5)", () => {
  const { engine, asked } = rowEngine(async () => rows)
  const source = threadsSource(engine, "p" as ProjectId)
  const listed = event(
    "thread.listed",
    { row: { ...row("t1", 40), title: "herons" } },
    { subject: "t1" }
  )
  const next = source.apply(rows, listed) as ThreadList
  expect(next.tasks.map((t) => t.id)).toEqual(["t1", "t3", "t2"])
  expect(next.tasks[0]).toEqual({
    ...row("t1", 40),
    title: "herons",
    seen: "u1",
    pinned: 4,
    stands: { stand: "open" },
    doing: { what: "think", since: 1 },
  })
  expect(next.at).toBe(listed.seq)
  // What the Task's row says again, the engine says: nothing is worked
  // out, and nothing is read.
  for (const fact of [
    event("message.posted", { text: "hi" }, { subject: "t1" }),
    event("turn.started", { turn: "u2" }, { subject: "t1" }),
    event("thread.renamed", { title: "x", was: "t1" }, { subject: "t1" }),
    event(
      "question.asked",
      { item: "q", title: "?", choices: [] },
      { subject: "t1" }
    ),
  ])
    expect(source.apply(rows, fact), fact.kind).toBe(rows)
  expect(asked).toEqual([])
})

test("a turn its reader saw that the row does not tell of, as one that ended silent, reads the row (#5390)", () => {
  const { engine } = rowEngine(async () => rows)
  const source = threadsSource(engine, "p" as ProjectId)
  const latest = { turn: "u1", state: "done" as const, began: 1 }
  const told: ThreadList = {
    ...rows,
    tasks: rows.tasks.map((task) => ({ ...task, latest })),
  }
  const saw = (turn: string) =>
    source.apply(told, of("thread.seen", { turn, person: "p" }))
  expect(isPart(saw("u9"))).toBe(true)
  expect(isPart(saw("u1"))).toBe(false)
})

test("the reader's own marks fold, as one gesture asks one call; what only the reader's read says is read by one row; another Person's marks change nothing (P4-5)", () => {
  const { engine, asked } = rowEngine(async () => rows)
  const source = threadsSource(engine, "p" as ProjectId)
  for (const [kind, payload] of marks) {
    const own = of(kind, { ...payload, person: "p" })
    const folded = source.apply(rows, own)
    expect(isPart(folded) || folded === READ_AGAIN, kind).toBe(false)
    const theirs = of(kind, { ...payload, person: "q" })
    expect(source.apply(rows, theirs), kind).toBe(rows)
  }
  const seen = source.apply(
    rows,
    of("thread.seen", { turn: "u1", person: "p" })
  )
  expect(
    (seen as ThreadList).tasks.find((task) => task.id === "t1")?.seen
  ).toBe("u1")
  expect(asked).toEqual([])
  // An Arc's own mark moves its unread count and the Arcs' sum, which
  // its read says.
  const arcs: ThreadList = {
    ...rows,
    tasks: rows.tasks.map((task) =>
      task.id === "t1" ? { ...task, kind: "arc" as const } : task
    ),
  }
  for (const [kind, payload] of marks)
    expect(
      isPart(source.apply(arcs, of(kind, { ...payload, person: "p" }))),
      kind
    ).toBe(true)
  // Where it stands for the reader is the engine's word, put in place;
  // for another Person, their read says it.
  const stands = of("thread.stands", {
    stands: { stand: "working" },
    person: "p",
  })
  const stood = source.apply(rows, stands) as ThreadList
  expect(stood.tasks[2]?.stands).toEqual({ stand: "working" })
  expect(stood.tasks[2]?.seen).toBe("u1")
  const another = of("thread.stands", {
    stands: { stand: "open" },
    person: "q",
  })
  expect(isPart(source.apply(rows, another))).toBe(true)
  // An Arc's kind and what it hears, and a wait's words, are the
  // reader's read.
  expect(isPart(source.apply(rows, of("thread.kind", { kind: "arc" })))).toBe(
    true
  )
  const waits = event(
    "thread.listed",
    {
      row: {
        ...row("t1", 40),
        waits: [{ source: "pulls", subject: "x", label: "#1", since: 1 }],
      },
    },
    { subject: "t1" }
  )
  expect(isPart(source.apply(rows, waits))).toBe(true)
  // A new title of a Task a row waits on, which that row names: whole.
  const waiting: ThreadList = {
    ...rows,
    tasks: [
      {
        ...row("t3", 30),
        waits: [{ source: "agents", subject: "t2", label: "t2", since: 1 }],
      },
      ...rows.tasks.slice(1),
    ],
  }
  const renamed = event(
    "thread.renamed",
    { thread: "t2", title: "x", was: "t2" },
    { subject: "t2" }
  )
  expect(source.apply(waiting, renamed)).toBe(READ_AGAIN)
  expect(source.apply(rows, renamed)).toBe(rows)
  // A row not held yet, and an Arc's, whose unread count and sum are the
  // reader's.
  const fresh = event(
    "thread.listed",
    { row: row("t9", 50) },
    { subject: "t9" }
  )
  expect(isPart(source.apply(rows, fresh))).toBe(true)
  const arc = event(
    "thread.listed",
    { row: { ...row("t2", 50), kind: "arc" } },
    { subject: "t2" }
  )
  expect(isPart(source.apply(rows, arc))).toBe(true)
  // Many rows moved: the list is read whole. One deleted leaves.
  const moved = event("marks.moved", { marks: [] }, { subject: "t1" })
  expect(source.apply(rows, moved)).toBe(READ_AGAIN)
  const gone = event("thread.deleted", { thread: "t2" }, { subject: "t2" })
  const left = source.apply(rows, gone) as ThreadList
  expect(left.tasks.map((t) => t.id)).toEqual(["t3", "t1"])
})

test("another Person's list keeps none of the reader's parts a row said whole carries none of (P4-5)", () => {
  // As `q` holds `t1`: no mark of `p`'s.
  const theirs: ThreadList = { ...rows, reader: "q", tasks: [row("t1", 10)] }
  const source = threadsSource(
    rowEngine(async () => theirs).engine,
    "p" as ProjectId
  )
  const listed = event(
    "thread.listed",
    { row: row("t1", 40) },
    { subject: "t1" }
  )
  const next = source.apply(theirs, listed) as ThreadList
  expect(next.tasks).toEqual([row("t1", 40)])
  for (const [kind, payload] of marks)
    expect(
      source.apply(theirs, of(kind, { ...payload, person: "p" })),
      kind
    ).toBe(theirs)
})

test("a Task that moved for another Person reads its row again, once in one write; for the reader the row and its stand are put (#3425)", async () => {
  const { engine, asked } = rowEngine(async () => ({
    at: 20,
    tasks: [row("t1", 40)],
  }))
  const source = threadsSource(engine, "p" as ProjectId)
  const listed = (person: string) =>
    event(
      "thread.listed",
      { row: { ...row("t1", 40), title: "herons" }, moved_for: person },
      { subject: "t1" }
    )
  const stands = (person: string) =>
    event(
      "thread.stands",
      { thread: "t1", stands: { stand: "working" }, person },
      { subject: "t1" }
    )
  expect(isPart(source.apply(rows, listed("q")))).toBe(true)
  // Read after the first of the two, the row holds the other.
  expect(isPart(source.apply(rows, stands("q")))).toBe(true)
  const read = await readRow(engine, "p" as ProjectId, "t1", 11)
  expect(read.covers({ ...listed("q"), seq: 12 })).toBe(true)
  expect(asked).toHaveLength(1)

  const older: ThreadList = { ...rows, rows: undefined }
  const stood = source.apply(rows, stands("p")) as ThreadList
  const put = source.apply(stood, listed("p")) as ThreadList
  expect(put.tasks[0]).toMatchObject({
    title: "herons",
    seen: "u1",
    stands: { stand: "working" },
  })
  expect(asked).toHaveLength(1)
  // A list that follows no rows goes by `thread.stands` alone, as an
  // older window does.
  expect(source.apply(older, listed("q"))).toBe(older)
  expect(isPart(source.apply(older, stands("q")))).toBe(true)
})

test("the writers put a held row said whole with no read, an Arc's too, and read a new one (P4-5)", () => {
  const { engine, asked } = rowEngine(async () => rows)
  const writers = writersSource(engine, "p" as ProjectId, "t3")
  const arc = event(
    "thread.listed",
    { row: { ...row("t2", 50), kind: "arc", title: "Memory" } },
    { subject: "t2" }
  )
  const next = writers.apply(rows, arc) as ThreadList
  expect(next.tasks.map((t) => [t.id, t.title])).toEqual([
    ["t2", "Memory"],
    ["t3", "t3"],
    ["t1", "t1"],
  ])
  const fresh = event(
    "thread.listed",
    { row: row("t9", 60) },
    { subject: "t9" }
  )
  expect(isPart(writers.apply(rows, fresh))).toBe(true)
  const seen = of("thread.seen", { turn: "u1", person: "p" })
  expect(isPart(writers.apply(rows, seen))).toBe(false)
  expect(asked).toEqual([])
})
