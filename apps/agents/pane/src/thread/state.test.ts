import type { Event, Participant } from "@banda/contract"
import type {
  Can,
  Item,
  ListedThread,
  Now,
  Subagent,
  ThreadView,
  TurnView,
} from "@banda/contract/agents"
import { expect, test } from "vitest"
import { agent, event, person, subagent as lane } from "../testing"
import { asked as askedOf, declined, declineOnce, openAsks } from "./asks"
import {
  EMPTY,
  apply,
  atWork,
  fromView,
  withPage,
  withWhole,
  planOf,
  proposedPlan,
  choose,
  chosen,
  rows,
  running,
  sent,
  type ThreadState,
  working,
  threadOf,
  writerOf,
  writing,
} from "./state"
import { steerable, waiting, waitingWord, whyWaits } from "./queued"
import { timeline } from "./timeline"
import { NOTHING } from "./turns"

function play(...events: Event[]) {
  return events.reduce(apply, EMPTY)
}

test("a turn's facts build the Thread a Person reads", () => {
  const state = play(
    event(
      "message.posted",
      { item: "m", turn: "u", text: "hi", images: [] },
      { author: person }
    ),
    event("turn.started", { turn: "u" }),
    event("thought.grew", { item: "t", turn: "u", text: "Hm" }),
    event("reply.grew", { item: "r", turn: "u", text: "Hel" }),
    event("reply.grew", { item: "r", turn: "u", text: "lo" }),
    event("tool.started", {
      item: "x",
      turn: "u",
      title: "Run",
      tool: "execute",
      status: "pending",
    }),
    event("tool.changed", { item: "x", status: "done" }),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(state.items.map((i) => [i.id, i.author.kind, i.body])).toEqual([
    ["m", "person", { kind: "message", text: "hi", images: [] }],
    ["t", "agent", { kind: "thought", text: "Hm" }],
    ["r", "agent", { kind: "message", text: "Hello", images: [] }],
    [
      "x",
      "agent",
      { kind: "tool", title: "Run", tool: "execute", status: "done" },
    ],
  ])
  const [turn] = state.turns
  expect(turn).toMatchObject({ id: "u", message: "m", state: "done" })
  // It ran from its start to its end, as the log's times say.
  expect(turn.started).toBeLessThan(turn.ended!)
  expect(working(state)).toBeUndefined()
})

test("an entry that points at another Task's Question carries its ids, and the line a window from before says", () => {
  // #3493: the Agent's `point`, as its fact comes.
  const points = { project: "p2", task: "t2", item: "q2" }
  const said = "Pricing asks you a Question: answer it there."
  const state = play(
    event("turn.started", { turn: "u" }),
    event("reply.grew", { item: "r", turn: "u", text: said, points })
  )
  expect(state.items.map((i) => i.body)).toEqual([
    { kind: "message", text: said, images: [], points },
  ])
})

test("a message names the other Thread whose Agent wrote it, and whether it answers", () => {
  const other: Participant = { kind: "agent", id: "b" }
  const state = play(
    event("message.posted", { item: "m", turn: "u", text: "hi", images: [] }),
    event(
      "message.posted",
      { item: "n", turn: "v", text: "go", images: [] },
      { author: person }
    ),
    event(
      "message.posted",
      { item: "r", turn: "w", text: "12 files", images: [], answers: true },
      { author: other }
    )
  )
  const [own, said, answer] = state.items
  expect(answer.body).toMatchObject({ kind: "message", answers: true })
  expect(own.body).not.toHaveProperty("answers")
  // The Project's other Threads, by their Agents: never this Thread's own.
  const listed = (id: string): ListedThread => ({
    id,
    agent: id,
    harness: "fake",
    title: `Task ${id}`,
    updated_at: 1,
    asking: [],
  })
  const writers = { threads: new Map([["b", listed("b")]]), self: "a" }
  expect(writerOf(writers, answer)).toMatchObject({ title: "Task b" })
  expect(writerOf(writers, own)).toBeUndefined()
  expect(writerOf(writers, said)).toBeUndefined()
  // A Thread the list no longer has is still another Thread; before the
  // list has come, nothing is said.
  expect(writerOf({ threads: new Map(), self: "a" }, answer)).toBe("gone")
  expect(writerOf({ threads: new Map(), self: "a" }, own)).toBeUndefined()
  expect(writerOf({ threads: new Map() }, answer)).toBeUndefined()
  // A Thread is found by its own ID too, as a fork finds the Thread it was
  // forked from.
  expect(threadOf(writers, "b")).toMatchObject({ title: "Task b" })
  expect(threadOf(writers, "c")).toBe("gone")
  expect(threadOf({ threads: new Map() }, "b")).toBeUndefined()
})

test("a reply names the message it answers, posted or steered into the turn that runs (#2742, row 68)", () => {
  const state = play(
    event("message.posted", { item: "m", turn: "u", text: "hi", images: [] }),
    event(
      "message.posted",
      { item: "n", turn: "v", text: "seats", images: [], replies: "m" },
      { author: person }
    ),
    event(
      "message.steered",
      { item: "s", turn: "v", text: "and Acme", images: [], replies: "m" },
      { author: person }
    )
  )
  const [own, reply, steered] = state.items
  expect(own.body).not.toHaveProperty("replies")
  expect(reply.body).toMatchObject({ kind: "message", replies: "m" })
  expect(steered.body).toMatchObject({ kind: "message", replies: "m" })
})

test("a reaction is set on a message once, and taken back leaves no list (#2742, rows 68 and 81)", () => {
  const posted = event("message.posted", {
    item: "m",
    turn: "u",
    text: "hi",
    images: [],
  })
  const react = (emoji: string, on: boolean) =>
    event("item.reacted", { item: "m", emoji, on }, { author: person })
  const set = play(posted, react("👍", true), react("👍", true))
  expect(set.items[0].body).toMatchObject({
    reactions: [{ by: person, emoji: "👍" }],
  })
  const back = apply(set, react("👍", false))
  expect(back.items[0].body).not.toHaveProperty("reactions")
})

test("a Question opens, then is answered or closed", () => {
  const asked = play(
    event(
      "message.posted",
      { item: "m", turn: "u", text: "go" },
      { author: person }
    ),
    event("question.asked", {
      item: "q",
      turn: "u",
      title: "Run it?",
      choices: [{ id: "allow", name: "Allow", allows: true }],
    })
  )
  expect(working(asked)?.id).toBe("u")
  const answered = apply(
    asked,
    event(
      "question.answered",
      { item: "q", choice: "allow" },
      { author: person }
    )
  )
  expect(answered.items[1].body).toMatchObject({
    state: "answered",
    answer: "allow",
  })
  const closed = apply(asked, event("question.closed", { item: "q" }))
  expect(closed.items[1].body).toMatchObject({ state: "closed" })
})

test("an issue the Agent drafted waits, then goes as the Person wrote it, or not (ADR 0039)", () => {
  const drafted = play(
    event("issue.drafted", {
      item: "i",
      turn: "u",
      fingerprint: "3124d1bf35ad",
      title: "Tabs break",
      body: "## What broke",
    })
  )
  expect(drafted.items[0].body).toEqual({
    kind: "issue",
    fingerprint: "3124d1bf35ad",
    title: "Tabs break",
    body: "## What broke",
    state: "drafted",
  })
  const sent = apply(
    drafted,
    event(
      "issue.answered",
      {
        item: "i",
        state: "sent",
        title: "Tabs break without a title",
        url: "https://github.com/0x1oceanlabs/banda/issues/412",
      },
      { author: person }
    )
  )
  expect(sent.items[0].body).toMatchObject({
    state: "sent",
    title: "Tabs break without a title",
    body: "## What broke",
    url: "https://github.com/0x1oceanlabs/banda/issues/412",
  })
  const cancelled = apply(
    drafted,
    event(
      "issue.answered",
      { item: "i", state: "cancelled" },
      { author: person }
    )
  )
  expect(cancelled.items[0].body).toMatchObject({ state: "cancelled" })
})

test("a Question with a form keeps what the Person filled in", () => {
  const form = [
    {
      id: "colour",
      title: "Colour",
      required: false,
      input: { kind: "text" },
    },
  ]
  const asked = play(
    event("question.asked", {
      item: "q",
      turn: "u",
      title: "Which colour?",
      choices: [{ id: "accept", name: "Submit", allows: true }],
      form,
    })
  )
  expect(asked.items[0].body).toMatchObject({ form, state: "open" })
  const answered = apply(
    asked,
    event(
      "question.answered",
      { item: "q", choice: "accept", values: { colour: "Blue" } },
      { author: person }
    )
  )
  expect(answered.items[0].body).toMatchObject({
    state: "answered",
    values: { colour: "Blue" },
  })
})

test("a tool call shows its content and what its command printed", () => {
  const diff = { kind: "diff", path: "a.md", old: "a", new: "b" }
  const state = play(
    event("tool.started", {
      item: "x",
      turn: "u",
      title: "Run",
      tool: "execute",
      status: "running",
      content: [],
    }),
    event("tool.output", { item: "x", text: "one\n", cut: false }),
    event("tool.output", { item: "x", text: "two\n", cut: true }),
    event("tool.changed", { item: "x", status: "done", exit: { code: 0 } }),
    event("tool.changed", { item: "x", content: [diff] })
  )
  expect(state.items[0].body).toEqual({
    kind: "tool",
    title: "Run",
    tool: "execute",
    status: "done",
    content: [diff],
    output: { text: "one\ntwo\n", cut: true, exit: { code: 0 } },
  })
})

test("a notice joins the Thread as its own line", () => {
  const state = play(
    event(
      "message.posted",
      { item: "m", turn: "u", text: "go" },
      { author: person }
    ),
    event("notice.posted", { item: "n", turn: "u", text: "Starts afresh." })
  )
  expect(state.items.map((i) => i.body)).toEqual([
    { kind: "message", text: "go" },
    { kind: "notice", text: "Starts afresh." },
  ])
})

test("an Arc's wake says which Task by its IDs; an older engine's says none, and is the line alone", () => {
  const task = "t1"
  const state = play(
    event("notice.posted", {
      item: "n",
      text: "A Task of yours asks you.",
      task,
    }),
    event("notice.posted", { item: "o", text: "A Task of yours asks you." })
  )
  expect(state.items.map((i) => i.body)).toEqual([
    { kind: "notice", text: "A Task of yours asks you.", task },
    { kind: "notice", text: "A Task of yours asks you." },
  ])
})

test("a notice posted for the Agent between turns is a line of no turn, which changes no turn", () => {
  const state = play(
    event(
      "message.posted",
      { item: "m", turn: "u", text: "go" },
      { author: person }
    ),
    event("turn.started", { turn: "u" }),
    event("turn.ended", { turn: "u", state: "done" }),
    event(
      "notice.posted",
      { item: "n", text: "Committed 1 file on main." },
      { author: person }
    )
  )
  const notice = state.items.at(-1)!
  expect([notice.turn, notice.body]).toEqual([
    undefined,
    { kind: "notice", text: "Committed 1 file on main." },
  ])
  expect(rows(state).at(-1)).toEqual({ kind: "item", item: notice })
  expect(state.turns.map((turn) => turn.can.fork)).toEqual([true])
})

test("an event already in the view, or one this window does not know, changes nothing", () => {
  const state = play(
    event(
      "message.posted",
      { item: "m", turn: "u", text: "hi", images: [] },
      { author: person }
    )
  )
  const old = { ...event("turn.started", { turn: "u" }), seq: state.at }
  expect(apply(state, old)).toBe(state)
  const newer = apply(
    state,
    event("turn.started", { turn: "u" }, { author: agent, version: 2 })
  )
  expect(newer.turns[0].state).toBe("queued")
  expect(newer.at).toBeGreaterThan(state.at)
  const unknown = apply(state, event("turn.paused", { turn: "u" }))
  expect(unknown.items).toBe(state.items)
})

test("a failed turn's outcome follows the last thing it wrote, and a message reads where its turn started", () => {
  const state = play(
    event(
      "message.posted",
      { item: "m1", turn: "u1", text: "go" },
      { author: person }
    ),
    event(
      "message.posted",
      { item: "m2", turn: "u2", text: "and" },
      { author: person }
    ),
    event("turn.started", { turn: "u1" }),
    event("reply.grew", { item: "r", turn: "u1", text: "Hm" }),
    event("turn.ended", { turn: "u1", state: "failed", reason: "It broke." }),
    event("turn.started", { turn: "u2" }),
    event("turn.ended", { turn: "u2", state: "stopped" })
  )
  expect(
    rows(state).map((row) => (row.kind === "item" ? row.item.id : row.turn.id))
  ).toEqual(["m1", "r", "u1", "m2", "u2"])
})

test("the Agent's words that only say its limit ran out are not said twice", () => {
  const said = "You've hit your weekly limit · resets Nov 13, 6am"
  const state = play(
    event(
      "message.posted",
      { item: "m", turn: "u1", text: "go" },
      { author: person }
    ),
    event("turn.started", { turn: "u1" }),
    event("reply.grew", { item: "r", turn: "u1", text: said }),
    event("turn.ended", {
      turn: "u1",
      state: "failed",
      reason: said,
      failure: { class: "usage_limit" },
    })
  )
  expect(
    rows(state).map((row) => (row.kind === "item" ? row.item.id : row.turn.id))
  ).toEqual(["m", "u1"])
})

test("a failed turn is tried again in a new turn", () => {
  const failed = play(
    event(
      "message.posted",
      { item: "m", turn: "u1", text: "go" },
      { author: person }
    ),
    event("turn.started", { turn: "u1" }),
    event("turn.ended", {
      turn: "u1",
      state: "failed",
      reason: "Fake needs you to sign in.",
      failure: { class: "sign_in" },
    })
  )
  expect(failed.turns[0].failure).toEqual({ class: "sign_in" })

  const again = apply(
    failed,
    event("turn.queued", { turn: "u2", message: "m" }, { author: person })
  )
  expect(working(again)?.id).toBe("u2")
  const state = [
    event("turn.started", { turn: "u2" }),
    event("reply.grew", { item: "r", turn: "u2", text: "Done." }),
    event("turn.ended", { turn: "u2", state: "done" }),
  ].reduce(apply, again)
  expect(
    rows(state).map((row) => (row.kind === "item" ? row.item.id : row.turn.id))
  ).toEqual(["m", "u1", "r"])
})

test("what waits stands behind a turn tried again once that one begins", () => {
  const said = (item: string, turn: string) =>
    event("message.posted", { item, turn, text: item }, { author: person })
  const state = play(
    said("m1", "u1"),
    event("turn.started", { turn: "u1" }),
    said("m2", "u2"),
    said("m3", "u3"),
    event("turn.ended", { turn: "u1", state: "failed", reason: "It broke." }),
    event("turn.queued", { turn: "u4", message: "m1" }, { author: person }),
    said("m5", "u5")
  )
  const order = (of: ThreadState) => of.turns.map((turn) => turn.id)
  expect(order(state)).toEqual(["u1", "u2", "u3", "u4", "u5"])
  const begun = apply(state, event("turn.started", { turn: "u4" }))
  expect(order(begun)).toEqual(["u1", "u4", "u2", "u3", "u5"])
  const next = apply(begun, event("turn.started", { turn: "u2" }))
  expect(order(next)).toEqual(order(begun))
})

test("the Thread's settings and the Harness's offer follow their facts", () => {
  const model = {
    id: "model",
    name: "Model",
    category: "model",
    value: "fast",
    choices: [
      { value: "fast", name: "Fast" },
      { value: "smart", name: "Smart" },
    ],
  }
  const state = play(
    event("thread.offered", {
      thread: "t",
      offer: {
        options: [model],
        plans: true,
        slash_commands: [],
        skills: [],
        no_images: false,
      },
    }),
    event("thread.configured", {
      thread: "t",
      settings: { mode: "supervised", plan: true, options: {} },
    })
  )
  expect(state.offer.plans).toBe(true)
  expect(state.settings.mode).toBe("supervised")
  expect(chosen(state.settings, model)).toBe("fast")
  const smart = choose(state.settings, "model", "smart")
  expect(chosen(smart, model)).toBe("smart")
  expect(smart.mode).toBe("supervised")
})

test("a turn Banda kept Supervised changes the Thread's settings alone, as the engine's next view has them (ADR 0014, decision 3)", () => {
  const view = {
    at: 0,
    task: { title: "Fix it", harness: "fake" },
    items: [],
    turns: [],
    settings: { mode: "full_access", plan: false, options: {} },
    offer: EMPTY.offer,
    held: false,
  } as unknown as ThreadView
  const supervised = { mode: "supervised", plan: false, options: {} } as const
  const kept = apply(
    fromView(view),
    event("thread.configured", {
      thread: "t",
      settings: supervised,
      supervised: {
        before: true,
        fence: { fence: "missing", why: "off", words: "BANDA_FENCE=off" },
      },
    })
  )
  expect({ ...kept, at: 0 }).toEqual(
    fromView({ ...view, settings: supervised })
  )
})

test("the Thread's own page says it is an Arc, and follows as it becomes one and a Task again (#3888)", () => {
  const task = { title: "Fix it", harness: "fake" }
  const view = { at: 0, task, items: [], turns: [] } as unknown as ThreadView
  const kindOf = (of: ThreadView, ...events: Event[]) =>
    events.reduce(apply, fromView(of)).kind
  const arc = { ...view, task: { ...view.task, kind: "arc" as const } }
  expect(kindOf(view)).toBeUndefined()
  expect(kindOf(arc)).toBe("arc")
  const becomes = (kind: "arc" | "task") =>
    event("thread.kind", { thread: "t", kind })
  expect(kindOf(view, becomes("arc"))).toBe("arc")
  expect(kindOf(arc, becomes("task"))).toBeUndefined()
})

test("an entry of a kind this window does not know is left out of the Thread (ADR 0103, decision 10)", () => {
  const known = play(
    event(
      "message.posted",
      { item: "m", turn: "u", text: "hi", images: [] },
      { author: person }
    ),
    event("turn.started", { turn: "u" }),
    event("tool.started", {
      item: "x",
      turn: "u",
      title: "Run",
      tool: "execute",
      status: "done",
      content: [],
    }),
    event("reply.grew", { item: "r", turn: "u", text: "Done." }),
    event("turn.ended", { turn: "u", state: "done" })
  )
  // Kinds a newer engine's view may hold, which no fact brings.
  const newer = (id: string, kind: string, title: string) =>
    ({
      id,
      turn: "u",
      author: agent,
      at: 3,
      body: { kind, title },
    }) as unknown as Item
  const [message, ...rest] = known.items
  const view = {
    at: known.at,
    task: { title: "hi", harness: "fake" },
    items: [
      message,
      newer("s", "reminder", "Look at the routes tomorrow"),
      ...rest,
      newer("c", "poll", "Which day suits?"),
    ],
    turns: known.turns,
    settings: known.settings,
    offer: known.offer,
    held: false,
  } as unknown as ThreadView
  const state = fromView(view)
  expect(state.items).toEqual(known.items)
  // No line, no gap and no work of theirs, so Find has nothing of theirs.
  expect(timeline(state, "Claude")).toEqual(timeline(known, "Claude"))
})

test("an Agent's plan is one item its steps change, and the context follows", () => {
  const steps = (...states: string[]) =>
    states.map((state, at) => ({ text: `Step ${at}`, state }))
  const state = play(
    event("plan.made", {
      item: "p",
      turn: "u",
      steps: steps("in_progress", "pending"),
    }),
    event("plan.changed", { item: "p", steps: steps("done", "in_progress") }),
    event("thread.used", { thread: "t", usage: { used: 500, size: 1000 } })
  )
  expect(state.items.map((i) => i.body)).toEqual([
    { kind: "plan", steps: steps("done", "in_progress") },
  ])
  expect(state.usage).toEqual({ used: 500, size: 1000 })
})

test("a pointer hears where in the log its Question last moved on another machine", () => {
  const state = play(
    event("pointed.moved", { entry: "p" }),
    event("pointed.moved", { entry: "q" }),
    event("pointed.moved", { entry: "p" })
  )
  expect(Object.keys(state.moved ?? {}).sort()).toEqual(["p", "q"])
  expect(state.moved?.p).toBeGreaterThan(state.moved?.q ?? Infinity)
})

const ids = (state: ReturnType<typeof play>) =>
  rows(state).map((row) => (row.kind === "item" ? row.item.id : row.turn.id))

/** What the engine says may be done with each of `turns`, and what a
 * message sent now does (`thread.can`, ADR 0170): the Pane works none of
 * it out but fork and rewind. */
const canSays = (turns: Record<string, Partial<Can>>, now: Now = "joins") =>
  event("thread.can", {
    thread: "t",
    now,
    turns: Object.entries(turns).map(([turn, can]) => ({
      turn,
      can: { ...NOTHING, ...can },
    })),
  })
/** A turn that waits, as the engine says it. */
const WAITS = { stop: true, edit: true, withdraw: true }

/** A Thread whose turn `u1` runs and has said "Waiting.", then `more`,
 * made after it so the log's order holds. */
function aTurnRuns(more: () => Event[] = () => []) {
  const base = play(
    event(
      "message.posted",
      { item: "m1", turn: "u1", text: "wait" },
      { author: person }
    ),
    event("turn.started", { turn: "u1" }),
    event("reply.grew", { item: "r1", turn: "u1", text: "Waiting." })
  )
  return more().reduce(apply, base)
}

test("a message sent into a running turn reads where it was sent", () => {
  const state = aTurnRuns(() => [
    event(
      "message.steered",
      { item: "s", turn: "u1", text: "also this", images: [] },
      { author: person }
    ),
    event("reply.grew", { item: "r2", turn: "u1", text: "Steered." }),
    event("turn.ended", { turn: "u1", state: "done" }),
  ])
  expect(ids(state)).toEqual(["m1", "r1", "s", "r2"])
  expect(state.items.find((i) => i.id === "s")?.turn).toBe("u1")
  expect(state.turns).toHaveLength(1)
})

test("editing a waiting draft request turns it into the editor's message", () => {
  const draft = { kind: "answer", field: 2 } as const
  const queued = aTurnRuns(() => [
    event(
      "message.posted",
      {
        item: "m2",
        turn: "u2",
        text: "You asked for a draft answer",
        draft,
      },
      { author: person }
    ),
  ])
  expect(queued.items.at(-1)?.body).toMatchObject({ draft })
  expect(sent(queued)).toEqual(["wait"])
  const edited = apply(
    queued,
    event(
      "message.edited",
      {
        item: "m2",
        text: "Explain the second choice",
      },
      { author: person }
    )
  )
  expect(edited.items.at(-1)?.body).toEqual({
    kind: "message",
    text: "Explain the second choice",
  })
  expect(sent(edited)).toEqual(["wait", "Explain the second choice"])
  // The Person can type the label too.
  const text = "You asked for a draft answer"
  const literal = apply(
    edited,
    event(
      "message.posted",
      { item: "m3", turn: "u3", text },
      { author: person }
    )
  )
  expect(sent(literal).at(-1)).toBe(text)
})

test("a waiting message shows after the Thread until its turn starts", () => {
  const queued = aTurnRuns(() => [
    event(
      "message.posted",
      { item: "m2", turn: "u2", text: "second" },
      { author: person }
    ),
    event(
      "message.posted",
      { item: "m3", turn: "u3", text: "third" },
      { author: person }
    ),
    canSays({ u2: WAITS, u3: WAITS }),
  ])
  expect(running(queued)?.id).toBe("u1")
  expect(waiting(queued).map(({ item }) => item.id)).toEqual(["m2", "m3"])
  expect(ids(queued)).toEqual(["m1", "r1"])

  const changed = [
    event(
      "message.edited",
      { item: "m2", text: "second, changed" },
      { author: person }
    ),
    event("turn.ended", { turn: "u3", state: "withdrawn" }),
    canSays({ u3: {} }),
  ].reduce(apply, queued)
  expect(waiting(changed).map(({ item }) => item.body)).toEqual([
    { kind: "message", text: "second, changed" },
  ])
  expect(ids(changed)).toEqual(["m1", "r1"])

  // Who changed it besides its author, as the engine says it (#3407).
  const other: Participant = { kind: "person", id: "ann" }
  const byOther = [
    event(
      "message.edited",
      { item: "m2", text: "Ann's", edited_by: [other] },
      { author: other }
    ),
    event(
      "message.edited",
      { item: "m2", text: "mine", edited_by: [other] },
      { author: person }
    ),
  ].reduce(apply, changed)
  expect(waiting(byOther).map(({ item }) => item.body)).toEqual([
    { kind: "message", text: "mine", edited_by: [other] },
  ])

  const started = [
    event("turn.ended", { turn: "u1", state: "done" }),
    event("turn.started", { turn: "u2" }),
    canSays({ u2: { stop: true } }),
  ].reduce(apply, changed)
  expect(waiting(started)).toEqual([])
  expect(ids(started)).toEqual(["m1", "r1", "m2"])
})

test("for an engine from before, which says no `now`, nothing of the queue is offered", () => {
  const said = aTurnRuns(() => [
    event(
      "message.posted",
      { item: "m2", turn: "u2", text: "second" },
      { author: person }
    ),
    canSays({ u1: { stop: true }, u2: WAITS }),
  ])
  // As its view gives it: what may be done, and no `now` to say it again.
  const old = apply(
    { ...said, now: undefined },
    event("turn.ended", { turn: "u1", state: "done" })
  )
  expect(waiting(old)).toEqual([])
  expect(steerable(old)).toBe(false)
  expect(old.turns.map((turn) => turn.can.stop)).toEqual([false, false])
})

test("a held queue works on nothing until a Person lets it go", () => {
  const stopped = aTurnRuns(() => [
    event(
      "message.posted",
      { item: "m2", turn: "u2", text: "second" },
      { author: person }
    ),
    canSays({ u2: WAITS }),
    event("thread.held", { thread: "t", held: true }, { author: person }),
    canSays({}, "stopping"),
    event("turn.ended", { turn: "u1", state: "stopped" }),
  ])
  expect(stopped.held).toBe(true)
  expect(working(stopped)).toBeUndefined()
  expect(waiting(stopped).map(({ turn }) => turn.id)).toEqual(["u2"])
  const resumed = apply(
    stopped,
    event("thread.held", { thread: "t", held: false }, { author: person })
  )
  expect(working(resumed)?.id).toBe("u2")
})

test("a waiting message sent now joins the running turn", () => {
  const state = aTurnRuns(() => [
    event(
      "message.posted",
      { item: "m2", turn: "u2", text: "now this" },
      { author: person }
    ),
    canSays({ u2: WAITS }),
    event("reply.grew", { item: "r1", turn: "u1", text: " Still." }),
    event("turn.ended", { turn: "u2", state: "withdrawn" }),
    canSays({ u2: {} }),
    event(
      "message.steered",
      { item: "m2", turn: "u1", text: "now this", images: [] },
      { author: person }
    ),
  ])
  expect(waiting(state)).toEqual([])
  expect(ids(state)).toEqual(["m1", "r1", "m2"])
})

test("a message its turn could not take waits for a turn of its own", () => {
  const state = aTurnRuns(() => [
    event(
      "message.steered",
      { item: "s", turn: "u1", text: "late", images: [] },
      { author: person }
    ),
    event("turn.ended", { turn: "u1", state: "done" }),
    event(
      "turn.queued",
      { turn: "u2", message: "s", by_person: true, requeued: true },
      { author: person }
    ),
    canSays({ u2: WAITS }, "starts"),
  ])
  expect(state.items.find((i) => i.id === "s")?.turn).toBeUndefined()
  expect(waiting(state).map(({ item }) => item.id)).toEqual(["s"])
  // As the engine says it, so its place in the queue says why (#3470).
  expect(waiting(state).map(waitingWord)).toEqual(["Not read, queued"])
  // Once its turn starts its Agent reads it: a restart that cuts the turn
  // leaves it only Queued.
  const cut = [
    event("turn.started", { turn: "u2" }),
    event("turn.queued", { turn: "u2", message: "s", by_person: true }),
    canSays({ u2: WAITS }, "stopping"),
  ].reduce(apply, state)
  expect(waiting(cut).map(waitingWord)).toEqual(["Queued"])
  expect(ids(state)).toEqual(["m1", "r1"])
})

test("a message sent now that its turn could not take waits again", () => {
  const state = aTurnRuns(() => [
    event(
      "message.posted",
      { item: "m2", turn: "u2", text: "now this" },
      { author: person }
    ),
    event("turn.ended", { turn: "u2", state: "withdrawn" }),
    event(
      "message.steered",
      { item: "m2", turn: "u1", text: "now this", images: [] },
      { author: person }
    ),
    event("turn.ended", { turn: "u1", state: "done" }),
    event("turn.queued", { turn: "u3", message: "m2" }, { author: person }),
    canSays({ u3: WAITS }, "starts"),
  ])
  expect(waiting(state).map(({ turn }) => turn.id)).toEqual(["u3"])
  expect(ids(state)).toEqual(["m1", "r1"])
})

test("once the engine says what may be done, the Pane works out only fork and rewind", () => {
  const can = { ...NOTHING, stop: true, steer: true }
  const said = play(
    event(
      "message.posted",
      { item: "m1", turn: "u1", text: "hello" },
      { author: person }
    ),
    event("thread.can", {
      thread: "t",
      now: "starts",
      turns: [{ turn: "u1", can: { ...NOTHING, stop: true, edit: true } }],
    }),
    event("turn.started", { turn: "u1" })
  )
  // Its turn runs, and the engine has yet to say what that changed.
  expect(said.turns[0].can.edit).toBe(true)
  expect(steerable(said)).toBe(false)
  const joins = apply(
    said,
    event("thread.can", {
      thread: "t",
      now: "joins",
      turns: [{ turn: "u1", can }],
    })
  )
  expect(joins.turns[0].can).toEqual(can)
  expect(steerable(joins)).toBe(true)
  // The Agent's own turn that asks takes no message until it is answered.
  const asks = event("thread.can", { thread: "t", now: "asks", turns: [] })
  expect(steerable(apply(joins, asks))).toBe(false)
  expect(apply(joins, asks).turns).toEqual(joins.turns)
})

test("whose turn a Person opened the engine says, and going back to it follows that (#2285)", () => {
  // Each turn says it as it is made, whoever wrote its message; a fact
  // from an engine before says none, and its message's author does.
  const ran = (turn: string, author: Participant, by_person?: boolean) => [
    event(
      "message.posted",
      { item: `m-${turn}`, turn, text: "hi", by_person },
      { author }
    ),
    event("turn.started", { turn }),
    event("turn.ended", { turn, state: "done" }),
  ]
  const state = play(
    ...ran("u1", agent, true),
    ...ran("u2", person, false),
    ...ran("u3", person)
  )
  const rewind = state.turns.map((turn) => turn.can.rewind)
  expect(rewind).toEqual([true, false, true])
})

test("what the Agent forgot, the engine says: none of it forks, and only its first is gone back to (#4733)", () => {
  const ran = (turn: string) => [
    event(
      "message.posted",
      { item: `m-${turn}`, turn, text: "hi" },
      { author: person }
    ),
    event("turn.started", { turn }),
    event("turn.ended", { turn, state: "done" }),
  ]
  const stopped = () => [
    event(
      "message.posted",
      { item: "m-s", turn: "s", text: "never read" },
      { author: person }
    ),
    event("turn.ended", { turn: "s", state: "stopped" }),
  ]
  const before = play(...ran("u1"), ...stopped(), ...ran("u2"))
  const cleared = apply(
    before,
    event("thread.can", {
      thread: "t",
      now: "starts",
      turns: [],
      forgotten: before.turns.map((turn) => turn.id),
    })
  )
  const after = ran("u3").reduce(apply, cleared)
  // Back to before the first message, a session starts anew.
  const expected = {
    fork: [false, false, false, true],
    rewind: [true, false, false, true],
  }
  for (const can of ["fork", "rewind"] as const) {
    expect(before.turns.map((turn) => turn.can[can])).not.toContain(false)
    expect(after.turns.map((turn) => turn.can[can])).toEqual(expected[can])
  }
})

test("a `now` this window does not know is carried, and the message is only Queued", () => {
  // An engine newer than the window says a `now` it has no words for
  // (ADR 0183): as this window's Stable did with `restarts`, it keeps it,
  // offers no Send now, and says no why.
  const later = "from_a_later_engine" as Now
  const said = play(
    event(
      "message.posted",
      { item: "m1", turn: "u1", text: "hello" },
      { author: person }
    ),
    event("thread.can", { thread: "t", now: later, turns: [] })
  )
  expect(said.now).toBe(later)
  expect(steerable(said)).toBe(false)
  expect(whyWaits(said.now, false, "Claude")).toBeUndefined()
})

test("what the Agent does by itself is a turn its notice starts", () => {
  const goes = play(
    event(
      "message.posted",
      { item: "m1", turn: "u1", text: "start a task" },
      { author: person }
    ),
    event("turn.started", { turn: "u1" }),
    event("reply.grew", { item: "r1", turn: "u1", text: "Started." }),
    event("turn.ended", { turn: "u1", state: "done" }),
    event("notice.posted", { item: "n", turn: "u2", text: "Writer went on." }),
    event("turn.queued", { turn: "u2", message: "n" }),
    event("turn.started", { turn: "u2" }),
    event("reply.grew", { item: "r2", turn: "u2", text: "Found it." })
  )
  const own = goes.turns[1]
  expect(ids(goes)).toEqual(["m1", "r1", "n", "r2"])
  expect(running(goes)?.id).toBe("u2")
  expect(own.message).toBe("n")
})

test("the Question the Agent waits on, and the no it takes from a message", () => {
  const choices = [
    { id: "always", name: "Always allow", allows: true, always: true },
    { id: "never", name: "Never", allows: false, always: true },
    { id: "allow", name: "Allow", allows: true, always: false },
    { id: "reject", name: "Reject", allows: false, always: false },
  ]
  const state = play(
    event("question.asked", { item: "q", turn: "u", title: "Run?", choices })
  )
  const question = askedOf(state)
  expect(question?.id).toBe("q")
  // Never one the Harness keeps for next time.
  expect(declineOnce(question!.body)).toBe("reject")
  const answered = apply(
    state,
    event(
      "question.answered",
      { item: "q", choice: "reject" },
      { author: person }
    )
  )
  expect(askedOf(answered)).toBeUndefined()
})

test("a reply in plan mode is a plan that waits for the Person", () => {
  const planning = { ...EMPTY, settings: { ...EMPTY.settings, plan: true } }
  const state = [
    event(
      "message.posted",
      { item: "m", turn: "u", text: "plan it", images: [] },
      { author: person }
    ),
    event("turn.started", { turn: "u" }),
    event("reply.grew", { item: "r", turn: "u", text: "# Fix it\n1. Read" }),
  ].reduce(apply, planning)
  // Not while the turn runs.
  expect(proposedPlan(state)).toBeUndefined()
  const done = apply(state, event("turn.ended", { turn: "u", state: "done" }))
  expect(proposedPlan(done)?.id).toBe("r")
  // News that left its Person nothing takes no plan away (#5390).
  const news = [
    event("message.posted", { item: "n", turn: "v", text: "news", images: [] }),
    event("turn.started", { turn: "v" }),
    event("reply.grew", { item: "s", turn: "v", text: "I look." }),
    event("turn.ended", { turn: "v", state: "done", silent: true }),
  ].reduce(apply, done)
  expect(proposedPlan(news)?.id).toBe("r")
  // Out of plan mode, a reply is a reply.
  const off = { ...done, settings: { ...done.settings, plan: false } }
  expect(proposedPlan(off)).toBeUndefined()
  // A turn asked for before plan mode made no plan, though plan mode is on.
  const before = {
    ...done,
    turns: done.turns.map((t) => ({ ...t, plan: false })),
  }
  expect(proposedPlan(before)).toBeUndefined()
})

/** Turn `turn` as its message `item` starts it. */
const begun = (item = "m", turn = "u") => [
  event(
    "message.posted",
    { item, turn, text: "hi", images: [] },
    { author: person }
  ),
  event("turn.started", { turn }),
]

const call = (item: string, tool: string, sub?: string, turn = "u") =>
  event("tool.started", {
    item,
    turn,
    ...(sub && { sub }),
    title: `Tool ${item}`,
    tool,
    status: "running",
    content: [],
  })

test("a sub-agent's entries stay out of the Thread, and its Question docks there naming who asks", () => {
  const state = play(
    ...begun(),
    event("subagent.started", { item: "s", subagent: lane("l") }),
    call("c", "read", "l"),
    event("thought.grew", { item: "t", turn: "u", sub: "l", text: "Hm" }),
    event("reply.grew", { item: "r", turn: "u", sub: "l", text: "Found it." }),
    event("tool.changed", { item: "c", status: "done" }),
    event("question.asked", {
      item: "q",
      turn: "u",
      sub: "l",
      title: "Run?",
      choices: [],
    })
  )
  expect(state.items.map((item) => item.id)).toEqual(["m", "s", "q"])
  expect(state.items[1].body).toEqual({ kind: "subagent", subagent: "l" })
  expect(state.items[2].body).toMatchObject({
    kind: "question",
    sub: "l",
    state: "open",
  })
  expect(askedOf(state)?.id).toBe("q")
  expect(state.edits).toEqual([])
})

test("what the Agent writes to a sub-agent after its brief is a row where it wrote it; the lane's copy stays out", () => {
  const messaged = (more: Record<string, unknown>) =>
    event("subagent.messaged", { item: "w", turn: "u", subagent: "l", ...more })
  const state = play(
    ...begun(),
    event("subagent.started", { item: "s", subagent: lane("l") }),
    // Queued for it at work: a row with no words.
    messaged({ item: "q" }),
    messaged({ text: "Read it" }),
    // Given again, it holds all its words so far.
    messaged({ text: "Read it once more." }),
    // The same words in the sub-agent's own lane.
    messaged({ item: "x", sub: "l", text: "Read it once more." })
  )
  expect(state.items.map((item) => item.id)).toEqual(["m", "s", "q", "w"])
  expect(state.items[2].body).toEqual({ kind: "messaged", subagent: "l" })
  expect(state.items[3].body).toEqual({
    kind: "messaged",
    subagent: "l",
    text: "Read it once more.",
  })
})

test("a sub-agent's edits come for its turn's changes, and go with the turn", () => {
  const diff = { kind: "diff", path: "/a.md", old: "one\n", new: "two\n" }
  const ended = (subagent: string, turn: string) =>
    event("subagent.ended", { subagent, turn, state: "done", ended: 9 })
  const state = play(
    ...begun(),
    event("subagent.started", { item: "s", subagent: lane("l") }),
    call("e", "edit", "l"),
    call("c", "execute", "l"),
    event("tool.changed", { item: "e", status: "done", content: [diff] }),
    event("turn.ended", { turn: "u", state: "done" }),
    ended("l", "u"),
    ...begun("m2", "v"),
    event("subagent.started", {
      item: "s2",
      subagent: lane("k", { turn: "v" }),
    }),
    call("f", "move", "k", "v"),
    event("turn.ended", { turn: "v", state: "done" }),
    ended("k", "v")
  )
  expect(state.items.map((item) => item.id)).toEqual(["m", "s", "m2", "s2"])
  expect(state.edits.map((item) => item.id)).toEqual(["e", "f"])
  expect(state.edits[0].body).toMatchObject({
    kind: "tool",
    tool: "edit",
    status: "done",
    content: [diff],
  })
  // Back to before the second turn, the first keeps its sub-agent.
  const rewound = apply(
    state,
    event("thread.rewound", { thread: "t", turn: "v" })
  )
  expect(rewound.items.map((item) => item.id)).toEqual(["m", "s"])
  expect(rewound.subagents.map((sub) => sub.id)).toEqual(["l"])
  expect(rewound.edits.map((item) => item.id)).toEqual(["e"])
  // An engine from before sub-agents says neither.
  const older = {
    at: 0,
    task: { title: "Fix it", harness: "fake" },
    items: [],
    turns: [],
    settings: EMPTY.settings,
    offer: EMPTY.offer,
    held: false,
  } as unknown as ThreadView
  expect(fromView(older)).toMatchObject({ subagents: [], edits: [] })
})

test("sub-agents keep the order they started in as they change and end", () => {
  const state = play(
    ...begun(),
    event("subagent.started", { item: "s", subagent: lane("a") }),
    // A nested one shows in its parent's lane, not in the Thread.
    event("subagent.started", {
      item: "n",
      subagent: lane("b", { parent: "a" }),
    }),
    event("subagent.started", { item: "z", subagent: lane("c") }),
    event("subagent.changed", {
      subagent: "a",
      title: "Review",
      role: "reviewer",
    }),
    event("subagent.ended", {
      subagent: "a",
      turn: "u",
      state: "failed",
      why: "It broke.",
      report: "Half done.",
      ended: 9,
    })
  )
  expect(state.subagents.map((sub) => sub.id)).toEqual(["a", "b", "c"])
  expect(state.items.map((item) => item.id)).toEqual(["m", "s", "z"])
  expect(state.subagents[0]).toMatchObject({
    title: "Review",
    role: "reviewer",
    state: "failed",
    why: "It broke.",
    report: "Half done.",
    ended: 9,
    can_stop: false,
  })
  // At work again, it has not ended; a cleared role is gone.
  const again = apply(
    state,
    event("subagent.changed", { subagent: "a", state: "running", role: null })
  )
  const a = again.subagents[0]
  expect(atWork(a)).toBe(true)
  expect(a.ended).toBeUndefined()
  expect(a.why).toBeUndefined()
  expect(a.role).toBeUndefined()
  expect(a.report).toBe("Half done.")
  expect(again.subagents.map((sub) => sub.id)).toEqual(["a", "b", "c"])
  // An end that says no why has none, and keeps the report it had.
  const stopped = [
    event("subagent.changed", {
      subagent: "a",
      why: "Waits on the build.",
      can_stop: true,
    }),
    event("subagent.ended", {
      subagent: "a",
      turn: "u",
      state: "stopped",
      ended: 12,
    }),
  ].reduce(apply, again).subagents[0]
  expect(stopped).toMatchObject({
    state: "stopped",
    ended: 12,
    can_stop: false,
    report: "Half done.",
  })
  expect(stopped.why).toBeUndefined()
})

test("while a sub-agent works, the Thread neither forks nor goes back", () => {
  const done = play(
    ...begun(),
    event("subagent.started", { item: "s", subagent: lane("l") }),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(done.turns[0].can).toMatchObject({ fork: false, rewind: false })
  for (const state of ["asks", "queued"] as const) {
    const now = apply(done, event("subagent.changed", { subagent: "l", state }))
      .turns[0].can
    // Only one that asks still works; a queued one has not started.
    const free = state === "queued"
    expect(now).toMatchObject({ fork: free, rewind: free })
  }
  const ended = apply(
    done,
    event("subagent.ended", {
      subagent: "l",
      turn: "u",
      state: "stopped",
      ended: 9,
    })
  )
  expect(ended.turns[0].can).toMatchObject({ fork: true, rewind: true })
})

test("a message says no only to the Agent's own Question", () => {
  const choices = [
    { id: "allow", name: "Allow", allows: true, always: false },
    { id: "reject", name: "Reject", allows: false, always: false },
  ]
  const lanes = play(
    event("question.asked", {
      item: "q1",
      turn: "u",
      sub: "l",
      title: "Run?",
      choices,
    })
  )
  // Docked, it stays open as the message goes to the Agent.
  expect(askedOf(lanes)?.id).toBe("q1")
  expect(declined(lanes)).toBeUndefined()
  const both = apply(
    lanes,
    event("question.asked", { item: "q2", turn: "u", title: "Edit?", choices })
  )
  expect(askedOf(both)?.id).toBe("q2")
  expect(declined(both)).toEqual({ item: "q2", choice: "reject" })
})

test("a message leaves an App's Question open, with its quiet line", () => {
  const choices = [
    { id: "once", name: "Once", allows: true, always: false },
    { id: "deny", name: "Deny", allows: false, always: false },
  ]
  const asking = play(
    event("question.asked", {
      item: "q1",
      turn: "u",
      title: "Let this Task use github.com in its browser on arc?",
      choices,
      app: "browser",
      note: "Once is for this Task.",
    })
  )
  // Docked, as the Agent's own, but its no holds for more than this
  // message: the Person presses it.
  expect(askedOf(asking)?.body).toMatchObject({
    app: "browser",
    note: "Once is for this Task.",
  })
  expect(declined(asking)).toBeUndefined()
})

test("a Question that holds a turn docks before one Banda keeps past its turn", () => {
  const choices = [
    { id: "accept", name: "Submit", allows: true, always: false },
    { id: "decline", name: "Skip", allows: false, always: false },
  ]
  const waits = play(
    event("question.asked", {
      item: "q1",
      turn: "u",
      title: "Which layout goes live?",
      choices,
      app: "agents.asks",
      about: "Both are built.",
    })
  )
  expect(askedOf(waits)?.id).toBe("q1")
  // A later turn's permission is the one its Harness waits on.
  const both = apply(
    waits,
    event("question.asked", { item: "q2", turn: "v", title: "Run?", choices })
  )
  expect(askedOf(both)?.id).toBe("q2")
})

test("every Question that waits is said, the one the Agent waits on first, each kind as it came", () => {
  const choices = [{ id: "yes", name: "Yes", allows: true, always: false }]
  const ask = (item: string, over: object = {}) =>
    event("question.asked", { item, turn: "u", title: "?", choices, ...over })
  const state = play(
    ask("kept", { app: "agents.asks" }),
    ask("lane", { sub: "l" }),
    ask("own"),
    ask("lane2", { sub: "m" }),
    ask("gone"),
    event(
      "question.answered",
      { item: "gone", choice: "yes" },
      { author: person }
    )
  )
  const ids = openAsks(state).map(({ id }) => id)
  expect(ids).toEqual(["own", "lane", "lane2", "kept"])
  expect(askedOf(state)?.id).toBe("own")
})

test("an answer keeps who answered and when", () => {
  const choices = [
    { id: "accept", name: "Submit", allows: true, always: false },
    { id: "decline", name: "Skip", allows: false, always: false },
  ]
  const asked = (item: string, app: string) =>
    event("question.asked", { item, turn: "u", title: "Which?", choices, app })
  const answered = (item: string) =>
    event("question.answered", { item, choice: "accept" }, { author: person })
  const state = play(
    asked("own", "agents.asks"),
    asked("app", "browser"),
    answered("own"),
    answered("app")
  )
  for (const id of ["own", "app"]) {
    const body = state.items.find((i) => i.id === id)?.body
    expect(body).toMatchObject({ answered_by: person })
    expect(body).toHaveProperty("answered_at")
  }
})

test("a sub-agent's plan is not the Agent's plan of its turn", () => {
  const planning = { ...EMPTY, settings: { ...EMPTY.settings, plan: true } }
  const plan = (item: string, sub?: string) =>
    event("question.asked", {
      item,
      turn: "u",
      ...(sub && { sub }),
      title: "Carry it out?",
      choices: [],
      plan: `# Plan ${item}`,
    })
  const state = [...begun(), plan("q1", "l")].reduce(apply, planning)
  expect(planOf(state.turns[0], state.items)).toBeUndefined()
  const own = apply(state, plan("q2"))
  expect(planOf(own.turns[0], own.items)?.id).toBe("q2")
})

test("the entry the Agent may still write is its last, a sub-agent's anchor too, but not a sub-agent's Question nor a message that waits", () => {
  const replied = play(
    ...begun(),
    event("reply.grew", { item: "r", turn: "u", text: "I'll split it." })
  )
  expect(writing(replied)?.id).toBe("r")
  const queued = apply(
    replied,
    event("message.posted", { item: "m2", text: "Then this" })
  )
  const waits = apply(
    queued,
    event("turn.queued", { turn: "u2", message: "m2" })
  )
  expect(waits.items.at(-1)?.id).toBe("m2")
  expect(writing(waits)?.id).toBe("r")
  // Its reply ends as it starts sub-agents: their anchors are its own.
  const started = apply(
    replied,
    event("subagent.started", { item: "s", subagent: lane("a") })
  )
  expect(writing(started)?.id).toBe("s")
  // A sub-agent's Question comes beside what it writes.
  const asked = apply(
    started,
    event("question.asked", {
      item: "q",
      turn: "u",
      sub: "a",
      title: "Allow pnpm vitest?",
      choices: [],
    })
  )
  expect(writing(asked)?.id).toBe("s")
})

test("a Crew's facts keep it beside its row, each agent in its place, and it goes with its turn", () => {
  const agent = (phase: number, index: number, state: string) => ({
    index,
    label: `agent ${phase}.${index}`,
    phase,
    state,
    attempt: 1,
  })
  const crew = {
    id: "w",
    turn: "u",
    title: "audit-routes",
    phases: [
      { index: 1, title: "Scan" },
      { index: 2, title: "Fix" },
    ],
    agents: [],
    state: "working",
    started: 1,
  }
  const working = play(
    ...begun(),
    event("crew.started", { item: "c", crew }),
    event("crew.progressed", {
      crew: "w",
      agents: [agent(2, 1, "running"), agent(1, 1, "running")],
      tokens: 10,
    }),
    event("crew.progressed", {
      crew: "w",
      agents: [agent(1, 1, "done")],
      log: "scanned",
    }),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(working.items.map((item) => item.id)).toEqual(["m", "c"])
  expect(working.items[1].body).toEqual({ kind: "crew", crew: "w" })
  const [kept] = working.crews
  expect(kept.agents.map((a) => [a.phase, a.index, a.state])).toEqual([
    [1, 1, "done"],
    [2, 1, "running"],
  ])
  expect([kept.log, kept.tokens]).toEqual(["scanned", 10])
  // Fork and rewind wait while it works.
  expect(working.turns[0].can.fork).toBe(false)

  const ended = apply(
    working,
    event("crew.ended", {
      crew: "w",
      turn: "u",
      state: "done",
      result: "ok",
      ended: 9,
    })
  )
  expect(ended.crews[0]).toMatchObject({
    state: "done",
    result: "ok",
    ended: 9,
  })
  expect(ended.turns[0].can.fork).toBe(true)
  // A turn after it went on with it; rewound, that turn goes and the Crew
  // stays, gone on with by none (#4647).
  const goneOn = {
    ...ended,
    turns: [...ended.turns, { ...ended.turns[0], id: "v" }],
    crews: [{ ...ended.crews[0], went_on: "v" }],
  }
  const back = apply(
    goneOn,
    event("thread.rewound", { thread: "t", turn: "v" })
  )
  expect(back.crews.map((crew) => [crew.id, crew.went_on])).toEqual([
    ["w", undefined],
  ])
  const rewound = apply(
    ended,
    event("thread.rewound", { thread: "t", turn: "u" })
  )
  expect(rewound.crews).toEqual([])
})

test("a Thread read in pages has the page before put ahead while it still begins where that was asked from (P4-1)", () => {
  const said = (id: string): Item => ({
    id,
    author: agent,
    at: 0,
    body: { kind: "thought", text: id },
  })
  const pageOf = (ids: string[], earlier?: string) =>
    ({
      ...EMPTY,
      items: ids.map(said),
      ...(earlier !== undefined && { earlier }),
    }) as unknown as ThreadView
  const latest = { ...EMPTY, items: [said("e"), said("f")], earlier: "e" }
  const ids = (state: ThreadState) => state.items.map((item) => item.id)

  const one = withPage(latest, pageOf(["c", "d"], "c"), "e")
  expect(ids(one)).toEqual(["c", "d", "e", "f"])
  expect(one.earlier).toBe("c")
  const whole = withPage(one, pageOf(["a", "b", "c"]), "c")
  expect(ids(whole)).toEqual(["a", "b", "c", "d", "e", "f"])
  expect(whole.earlier).toBeUndefined()

  // A message that waits is held last: the page it came in has it again.
  const waits = { ...latest, items: [...latest.items, said("d")] }
  expect(ids(withPage(waits, pageOf(["c", "d"], "c"), "e"))).toEqual([
    "c",
    "e",
    "f",
    "d",
  ])

  // Read again since, it begins elsewhere: the page goes nowhere.
  const again = { ...latest, items: [said("h")], earlier: "h" }
  expect(withPage(again, pageOf(["c", "d"], "c"), "e")).toBe(again)
})

test("the page before gives its sub-agents their brief and report, which the latest left out (#5307)", () => {
  const older = lane("a", { state: "done", ended: 2 })
  const rerun = lane("b", { report: "Again" })
  const own = lane("c", { turn: "v" })
  const latest = {
    ...EMPTY,
    items: [],
    subagents: [older, rerun, own],
    earlier: "e",
  }
  const page = (subagents?: Subagent[]) =>
    ({ ...EMPTY, items: [], subagents }) as unknown as ThreadView
  const told = { prompt: "Look", report: "Found it" }
  const next = withPage(
    latest,
    page([
      { ...older, ...told },
      { ...rerun, ...told },
    ]),
    "e"
  )
  expect(next.subagents).toEqual([
    { ...older, ...told },
    // What it holds is newer than the page's.
    { ...rerun, prompt: "Look", report: "Again" },
    own,
  ])
  expect(next.subagents[2]).toBe(own)
  // An engine from before gives none with a page.
  expect(withPage(latest, page(), "e").subagents).toBe(latest.subagents)
})

test("the page before brings its turns, in the order they were made (#5307)", () => {
  const ran = (id: string, message: string, more: Partial<TurnView> = {}) => ({
    id,
    message,
    state: "done" as const,
    by_person: true,
    can: { ...NOTHING, fork: true, rewind: true },
    ...more,
  })
  // The latest has the Task's first turn, and of a message tried again
  // both turns, though the first ran on the page before.
  const retried = ran("u3", "c", { can: { ...NOTHING, fork: true } })
  const latest: ThreadState = {
    ...EMPTY,
    at: 5,
    now: "starts",
    items: [],
    turns: [ran("u0", "a"), ran("u2", "c"), retried],
    earlier: "e",
  }
  const page = (at: number, turns: TurnView[]) =>
    ({ ...EMPTY, at, items: [], turns }) as unknown as ThreadView
  const held = ran("u2", "c", { reason: "as the page has it" })
  const next = withPage(latest, page(5, [ran("u1", "b"), held]), "e")
  expect(next.turns).toEqual([
    latest.turns[0],
    ran("u1", "b"),
    latest.turns[1],
    retried,
  ])
  // Read as a turn ran, which ended since: what may be done is worked out.
  const busy = ran("u1", "b", { can: NOTHING })
  expect(withPage(latest, page(4, [busy]), "e").turns).toEqual(next.turns)
  // One held keeps its place, though its machine's clock is behind the one
  // the Task came from.
  const here = { ...latest, turns: [...latest.turns, ran("u19", "h")] }
  const came = withPage(here, page(5, [ran("u1", "b")]), "e")
  expect(came.turns.map((turn) => turn.id)).toEqual([
    "u0",
    "u1",
    "u2",
    "u3",
    "u19",
  ])
  // An engine from before brings none.
  expect(withPage(latest, page(5, []), "e").turns).toBe(latest.turns)
  // One made since, of a message held or that came after, comes by its
  // own event.
  const m = (id: string): Item => ({
    id,
    author: person,
    at: 0,
    body: { kind: "message", text: id, images: [] },
  })
  const holds = { ...latest, items: [m("e")] }
  const all = page(6, [ran("u1", "b"), ran("u4", "e"), ran("u5", "f")])
  const since = withPage(
    holds,
    { ...all, items: [m("b"), m("e"), m("f")] },
    "e"
  )
  expect(since.turns.map((turn) => turn.id)).toEqual(["u0", "u1", "u2", "u3"])
})

test("a page read before a turn not held changed, or before a rewind, goes nowhere (#5307)", () => {
  const all = play(
    event(
      "message.posted",
      { item: "m1", turn: "u1", text: "go" },
      { author: person }
    ),
    event(
      "message.posted",
      { item: "m2", turn: "u2", text: "go on" },
      { author: person }
    )
  )
  const paged = { ...all, earlier: "m1" }
  const page = (at: number) =>
    ({ ...EMPTY, at, items: [], turns: [] }) as unknown as ThreadView
  const takes = (state: ThreadState, at: number) =>
    withPage(state, page(at), "m1") !== state
  const knows = apply(paged, canSays({ u2: WAITS }))
  expect(takes(knows, all.at)).toBe(true)
  const lacks = apply(paged, canSays({ u0: {} }))
  expect(takes(lacks, all.at)).toBe(false)
  expect(takes(lacks, lacks.at)).toBe(true)
  const back = apply(
    paged,
    event("thread.rewound", { thread: "t", turn: "u2" })
  )
  expect(takes(back, all.at)).toBe(false)
  expect(takes(back, back.at)).toBe(true)
})

test("an entry a page cut is put whole in its place, only while it still says it was cut (P4-1a-2)", () => {
  const ran = (text: string, more: boolean): Item => ({
    id: "t",
    author: agent,
    at: 0,
    body: {
      kind: "tool",
      title: "Run",
      tool: "execute",
      status: "done",
      content: [],
      output: { text, cut: false },
      ...(more && { more }),
    },
  })
  const page = { ...EMPTY, items: [ran("head", true)] }
  const was = page.items[0]
  const whole = withWhole(page, ran("head and the rest", false), was)
  expect(whole.items[0]).toEqual(ran("head and the rest", false))
  // An event on it since it was asked: the read goes nowhere.
  const since = { ...page, items: [ran("head and more", true)] }
  expect(withWhole(since, ran("older", false), was)).toBe(since)

  // A read of all, as a find asks, gives it whole too: before the
  // entries held, or with all of them held.
  const all = { ...EMPTY, items: [ran("head and the rest", false)] }
  const cut = { ...page, earlier: "t" }
  const found = withPage(cut, all as unknown as ThreadView, "t")
  expect(found.items).toEqual([ran("head and the rest", false)])
  const held = withPage(page, all as unknown as ThreadView, undefined)
  expect(held.items).toEqual([ran("head and the rest", false)])
})
