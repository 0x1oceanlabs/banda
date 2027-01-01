import type { ListedThread } from "@banda/contract/agents"
import { NO_REASON } from "@banda/ui/pane"
import { expect, test } from "vitest"
import { ANSWER, listedOf, RETRY, SHOW } from "./rows"
import { tells } from "./list"

const thread = (more: Partial<ListedThread> = {}): ListedThread => ({
  id: "t1",
  agent: "a1",
  harness: "claude",
  title: "Hello",
  updated_at: 5,
  asking: [],
  ...more,
})

// Where its engine says a Task stands (ADR 0169): its row's mark is made
// of it, so each case says it as the engine would.
const WORKS = { stand: "working" } as const
const OPEN = { stand: "open" } as const
const ASKS = { stand: "turn", calls: "asking" } as const
const DONE = { stand: "turn", calls: "done" } as const
const FAILED = { stand: "turn", calls: "failed" } as const

test("a quiet Thread lists its title, Harness, Agent and what it was asked", () => {
  const listed = listedOf(
    thread({ message: "fix the form\nand more" }),
    "Claude"
  )
  expect(listed).toMatchObject({
    id: "t1",
    title: "Hello",
    mark: "rest",
    changed: 5,
    said: "fix the form",
    by: "Claude",
    harness: "claude",
    agent: "a1",
    pane: { kind: "agents.task", args: { thread: "t1", harness: "claude" } },
  })
  expect(listed.calls).toBeUndefined()
  expect(listed.began).toBeUndefined()
})

test("a Thread an Agent started names its parent; one its Person started names none (ADR 0098, decision 24)", () => {
  expect(listedOf(thread({ parent: "t0" }), "Claude").parent).toBe("t0")
  expect(listedOf(thread(), "Claude")).not.toHaveProperty("parent")
})

test("a listed thread says who asks: only the first Question's sub-agent", () => {
  const asks = (asking: ListedThread["asking"]) =>
    listedOf(thread({ asking, stands: ASKS }), "Claude").asker
  const reviewer = { item: "q1", title: "pnpm vitest", asker: "Reviewer" }
  const own = { item: "q2", title: "Run npm test?" }
  expect(asks([reviewer, own])).toBe("Reviewer")
  expect(asks([own, reviewer])).toBeUndefined()
  expect(
    listedOf(thread({ asking: [own], stands: ASKS }), "Claude")
  ).not.toHaveProperty("asker")
})

test("a Thread that asks says what it asks", () => {
  const asking = thread({
    latest: { turn: "u1", state: "running", began: 3 },
    asking: [{ item: "q1", title: "Run npm test?" }],
    stands: ASKS,
  })
  expect(listedOf(asking, "Claude")).toMatchObject({
    mark: "asking",
    calls: "Run npm test?",
    began: 3,
  })
})

test("a Thread at work lists what it does, in the window's words (ADR 0099, decision 11)", () => {
  const working = thread({
    latest: { turn: "u1", state: "running", began: 3 },
    doing: { what: "execute", title: "pnpm test", since: 4 },
    stepped: 6,
    compacting: true,
    limit_until: 9000,
    stands: WORKS,
  })
  expect(listedOf(working, "Claude")).toMatchObject({
    mark: "working",
    began: 3,
    doing: { what: "execute", title: "pnpm test", since: 4 },
    stepped: 6,
    limitUntil: 9000,
  })
  const listed = listedOf(thread(), "Claude")
  for (const field of ["doing", "stepped", "limitUntil"])
    expect(listed).not.toHaveProperty(field)
})

test("a Thread lists how many lines its last turn that ended changed, and nothing when it changed none (ADR 0098, decision 8)", () => {
  const done = thread({
    latest: { turn: "u1", state: "done", began: 3 },
    changed_lines: { added: 38, removed: 9 },
  })
  expect(listedOf(done, "Claude").changedLines).toEqual({
    added: 38,
    removed: 9,
  })
  expect(listedOf(thread(), "Claude")).not.toHaveProperty("changedLines")
  // And how far its Plan is, while it has one (ADR 0163).
  const planned = thread({
    plan: [
      { text: "Write it", state: "done" },
      { text: "Amend it", state: "waits", needs: "Read #1" },
    ],
  })
  expect(listedOf(planned, "Claude").plan).toEqual({
    done: 1,
    of: 2,
    waits: true,
  })
  expect(listedOf(thread(), "Claude")).not.toHaveProperty("plan")
  // Where its engine holds it by a step that waits, its row says what
  // the step needs (decision 6); open, it says nothing.
  const held = { stand: "turn", calls: "held" } as const
  expect(listedOf({ ...planned, stands: held }, "Claude").calls).toBe("Read #1")
  expect(listedOf({ ...planned, stands: OPEN }, "Claude").calls).toBeUndefined()
})

test("a failed Thread says why, or that it failed", () => {
  const failed = (reason?: string) =>
    thread({
      latest: { turn: "u1", state: "failed", began: 3, reason },
      stands: FAILED,
    })
  expect(listedOf(failed("Sign in to Codex"), "").calls).toBe(
    "Sign in to Codex"
  )
  expect(listedOf(failed(), "").calls).toBe(NO_REASON)
  const seen = { ...failed(), seen: "u1", stands: OPEN }
  expect(listedOf(seen, "").calls).toBeUndefined()
})

test("a done Thread says what its Agent told of its turn, once it is unseen", () => {
  const done = (note?: string) =>
    thread({
      latest: { turn: "u1", state: "done", began: 3, note },
      stands: DONE,
    })
  expect(listedOf(done("PR #470 is open"), "")).toMatchObject({
    mark: "done",
    calls: "PR #470 is open",
  })
  expect(listedOf(done(), "").calls).toBeUndefined()
  const seen = { ...done("PR #470 is open"), seen: "u1", stands: OPEN }
  expect(listedOf(seen, "").calls).toBeUndefined()
})

test("a command its Harness declined calls as done, saying why, and offers no Try again", () => {
  const declined = thread({
    latest: {
      turn: "u1",
      state: "failed",
      began: 3,
      reason: "Claude Code cannot clear its conversation inside a Task.",
      failure: { class: "provider", refused: true },
    },
    stands: DONE,
  })
  expect(tells(declined)).toBe("done")
  expect(listedOf(declined, "", "p")).toMatchObject({
    mark: "done",
    calls: "Claude Code cannot clear its conversation inside a Task.",
  })
  expect(listedOf(declined, "", "p").answers).toBeUndefined()
})

test("what it was asked shows only when it says more than the title", () => {
  expect(listedOf(thread({ message: "Hello" }), "").said).toBeUndefined()
})

test("a new Thread with no title yet is a New Thread", () => {
  expect(listedOf(thread({ title: "" }), "").title).toBe("New Task")
})

test("a Thread whose turn finished says whether its Person saw it, for Mark as unread", () => {
  const ended = (state: "done" | "failed" | "stopped") =>
    thread({ latest: { turn: "u1", state, began: 3 } })
  expect(listedOf(ended("done"), "").seen).toBe(false)
  expect(listedOf({ ...ended("done"), seen: "u1" }, "").seen).toBe(true)
  expect(listedOf({ ...ended("failed"), seen: "u1" }, "").seen).toBe(true)
  // Stopped by the Person, running, or not begun: nothing to see.
  expect(listedOf(ended("stopped"), "").seen).toBeUndefined()
  const running = thread({ latest: { turn: "u1", state: "running", began: 3 } })
  expect(listedOf(running, "").seen).toBeUndefined()
  // It finished one before, which its Person saw: it says so at work too.
  expect(listedOf(ended("stopped"), "").finished).toBeUndefined()
  expect(listedOf({ ...running, seen: undefined }, "").finished).toBeUndefined()
  expect(listedOf({ ...running, seen: "u0" }, "").finished).toBe(true)
  expect(listedOf(ended("done"), "").finished).toBe(true)
  // A failure is no work done, and takes none of what was done before.
  expect(listedOf({ ...ended("failed"), seen: "u0" }, "").finished).toBe(true)
  expect(
    listedOf({ ...ended("failed"), seen: "u1" }, "").finished
  ).toBeUndefined()
  expect(listedOf(thread(), "").seen).toBeUndefined()
})

test("a renamed Thread lists the title it had before", () => {
  expect(listedOf(thread({ was: "hello there" }), "").was).toBe("hello there")
  expect(listedOf(thread(), "").was).toBeUndefined()
})

test("a toast answers a Question by its choices, and a failed turn by trying again or signing in", () => {
  const choices = [
    { id: "always", name: "Always", allows: true, always: true },
    { id: "once", name: "Allow", allows: true, always: false },
    { id: "no", name: "Deny", allows: false, always: false },
  ]
  const asking = thread({
    latest: { turn: "u1", state: "running", began: 3 },
    asking: [{ item: "q1", title: "Run npm test?", choices }],
    stands: ASKS,
  })
  expect(listedOf(asking, "", "p").answers).toEqual([
    {
      label: "Allow",
      action: ANSWER,
      args: { project: "p", item: "q1", choice: "once" },
    },
    {
      label: "Deny",
      action: ANSWER,
      args: { project: "p", item: "q1", choice: "no" },
    },
  ])
  // Each Question says the same of itself, with its answers.
  const more = {
    ...asking,
    asking: [
      ...asking.asking,
      { item: "q2", title: "**Where?**", asker: "Reviewer" },
      { item: "q3", title: "Push?", choices },
    ],
  }
  expect(listedOf(more, "", "p")).toMatchObject({
    calls: "Run npm test?",
    asks: [
      { by: "q1", calls: "Run npm test?", answers: [{ label: "Allow" }, {}] },
      { by: "q2", calls: "Where?", asker: "Reviewer" },
      { by: "q3", calls: "Push?", answers: [{ label: "Allow" }, {}] },
    ],
  })
  // One with a form is answered in its Thread: no buttons.
  const form = thread({
    latest: { turn: "u1", state: "running", began: 3 },
    asking: [{ item: "q1", title: "Which?" }],
    stands: ASKS,
  })
  expect(listedOf(form, "", "p").answers).toBeUndefined()

  const failed = (failure?: { class: "sign_in" }) =>
    thread({
      latest: {
        turn: "u1",
        state: "failed",
        began: 3,
        ...(failure && { failure }),
      },
      stands: FAILED,
    })
  expect(listedOf(failed(), "", "p").answers).toEqual([
    { label: "Try again", action: RETRY, args: { project: "p", turn: "u1" } },
  ])
  expect(listedOf(failed({ class: "sign_in" }), "", "p").answers).toMatchObject(
    [{ label: "Sign in", action: SHOW }]
  )
  // Seen, it calls no more.
  const seen = { ...failed(), seen: "u1", stands: OPEN }
  expect(listedOf(seen, "", "p").answers).toBeUndefined()
})

test("a Thread is archived while its host's archive holds: nothing happened since, and it neither works nor asks", () => {
  const done = thread({ latest: { turn: "u1", state: "done", began: 3 } })
  expect(listedOf({ ...done, archived: { at: 5 } }, "").archived).toBe(true)
  // It lists when it was archived, which the Archive counts from.
  expect(listedOf({ ...done, archived: { at: 9 } }, "")).toMatchObject({
    archived: true,
    archivedAt: 9,
  })
  // Something new in it brings it back, with no time of its archive.
  const back = listedOf({ ...done, archived: { at: 4 } }, "")
  expect(back.archived).toBeUndefined()
  expect(back).not.toHaveProperty("archivedAt")
  const running = thread({
    archived: { at: 9 },
    latest: { turn: "u1", state: "running", began: 3 },
    stands: WORKS,
  })
  expect(listedOf(running, "").archived).toBeUndefined()
  const asking = {
    ...done,
    archived: { at: 9 },
    asking: [{ item: "q", title: "?" }],
    stands: ASKS,
  }
  expect(listedOf(asking, "").archived).toBeUndefined()
  expect(listedOf(done, "").archived).toBeUndefined()
})

test("a closed Task still holds a message from an untrusted Project (#3425)", () => {
  const held = thread({
    asking: [{ item: "q", title: "?", held: "A message" }],
    stands: ASKS,
  })
  const closed = { ...held, archived: { at: 9, by: "p1", close_id: "c1" } }
  expect(listedOf(closed, "")).toMatchObject({
    mark: "asking",
    archived: "closed",
    closeId: "c1",
  })
  expect(listedOf({ ...held, closing: "c1" }, "")).toMatchObject({
    archived: "closed",
    closeId: "c1",
  })
})

test("a put-off Thread lists its Later, and whether its Person saw it wake", () => {
  const person = { kind: "person", id: "p1" } as const
  const later = { at: 1, by: person, until: 9 }
  expect(listedOf(thread({ later }), "Claude").later).toEqual({
    at: 1,
    until: 9,
  })
  const retry = thread({ later: { ...later, resume: "u1" } })
  expect(listedOf(retry, "").later).toEqual({ at: 1, until: 9, resume: "u1" })
  const seen = thread({ later: { ...later, woke_seen: "dismissed" } })
  expect(listedOf(seen, "Claude").later).toEqual({
    at: 1,
    until: 9,
    wokeSeen: true,
  })
})

test("a Thread lists whether its reader may change it, where its engine says (#4286)", () => {
  expect(listedOf(thread({ manages: false }), "Claude").manages).toBe(false)
  expect(listedOf(thread({ manages: true }), "Claude").manages).toBe(true)
  expect(listedOf(thread(), "Claude")).not.toHaveProperty("manages")
})

test("a pinned Thread lists when it was pinned, one not pinned nothing (#3205)", () => {
  expect(listedOf(thread({ pinned: 7 }), "Claude").pinned).toBe(7)
  expect(listedOf(thread({}), "Claude")).not.toHaveProperty("pinned")
})

test("a Thread put off Someday lists it, which no time tells from until done (ADR 0098, decision 12)", () => {
  const person = { kind: "person", id: "p1" } as const
  const someday = { at: 1, by: person, someday: true }
  expect(listedOf(thread({ later: someday }), "Claude").later).toEqual({
    at: 1,
    someday: true,
  })
  const done = { at: 1, by: person, someday: false }
  expect(listedOf(thread({ later: done }), "Claude").later).toEqual({ at: 1 })
})

test("a Thread whose sub-agents work on after its turn lists as working, with line 2's words (ADR 0103, decisions 19 and 32)", () => {
  const latest = { turn: "u1", state: "done" as const, began: 1 }
  const listed = listedOf(
    thread({
      latest,
      subagents: { working: 1, failed: 1, only: "Reviewer" },
      stands: WORKS,
    }),
    "Claude"
  )
  expect(listed.mark).toBe("working")
  expect(listed.subagents).toEqual({
    working: 1,
    failed: 1,
    said: "Waiting on Reviewer",
  })
  expect(listedOf(thread(), "Claude")).not.toHaveProperty("subagents")
})

test("a Thread whose Crew works on lists as working, line 2 naming the Crew and its phase (ADR 0103, decision 32)", () => {
  const latest = { turn: "u1", state: "done" as const, began: 1 }
  const crew = { title: "audit-routes", phase: "Fix", done: 4, of: 7 }
  const listed = listedOf(thread({ latest, crew, stands: WORKS }), "Claude")
  expect(listed.mark).toBe("working")
  expect(listed.subagents).toEqual({
    working: 0,
    failed: 0,
    said: "Crew audit-routes · Fix 4/7",
  })
  // Before any phase, its name alone; its words before its sub-agents'.
  const early = listedOf(
    thread({
      latest,
      crew: { ...crew, phase: "", done: 0, of: 0 },
      subagents: { working: 1, failed: 0, only: "Reviewer" },
    }),
    "Claude"
  )
  expect(early.subagents?.said).toBe("Crew audit-routes")
})

test("the turn Claude went on with after a Crew calls with the Crew's end, and nothing more (ADR 0103, decision 33)", () => {
  const latest = { turn: "u2", state: "done" as const, began: 1, note: "Hi" }
  const listed = listedOf(
    thread({
      latest,
      crew_ended: { title: "audit-routes", state: "done", failed: 2 },
      stands: DONE,
    }),
    "Claude"
  )
  expect(listed.mark).toBe("done")
  expect(listed.calls).toBe("Crew audit-routes finished · 2 failed")
  expect(listedOf(thread({ latest, stands: DONE }), "Claude").calls).toBe("Hi")
})

test("a row's mark is made of where its engine says the Task stands, whatever its turns would say (ADR 0169)", () => {
  const running = { turn: "u1", state: "running", began: 3 } as const
  const ended = { turn: "u1", state: "done", began: 3 } as const
  const mark = (more: Partial<ListedThread>) =>
    listedOf(thread(more), "Claude").mark
  expect(mark({ stands: WORKS })).toBe("working")
  expect(mark({ stands: ASKS })).toBe("asking")
  expect(mark({ stands: FAILED })).toBe("failed")
  expect(mark({ stands: DONE })).toBe("done")
  // Put off while it works or asks, it does so on (`Stands.does`).
  expect(mark({ stands: { stand: "later", does: "working" } })).toBe("working")
  expect(mark({ stands: { stand: "later", does: "asking" } })).toBe("asking")
  // The word a moment behind the facts: the row waits for it.
  expect(mark({ latest: running, stands: OPEN })).toBe("rest")
  expect(mark({ latest: ended, stands: WORKS })).toBe("working")
  // Put off, archived, held, woken or waiting on a fact, it rests, and
  // the row carries the word for where it stands.
  for (const stands of [
    { stand: "later" },
    { stand: "archived" },
    { stand: "waits_on" },
    { stand: "turn", calls: "held" },
    { stand: "turn", calls: "woke" },
  ] as const) {
    const row = listedOf(thread({ latest: ended, stands }), "Claude")
    expect([row.mark, row.stands], stands.stand).toEqual(["rest", stands])
  }
  // Its Person's turn with nothing called aloud: the row says what a
  // step that waits needs, woken too.
  const plan = [{ text: "Amend it", state: "waits", needs: "Read #1" }] as const
  for (const calls of ["held", "woke"] as const) {
    const turn = thread({ plan: [...plan], stands: { stand: "turn", calls } })
    expect(listedOf(turn, "Claude").calls, calls).toBe("Read #1")
  }
  // None said, as by an engine older than the word: it rests.
  const old = listedOf(thread({ latest: running }), "Claude")
  expect(old.mark).toBe("rest")
  expect(old).not.toHaveProperty("stands")
})

test("a Thread whose Agent went into a wait carries what it told its Person of it, and waits on it (ADR 0168)", () => {
  const waits = [
    {
      source: "pulls",
      subject: "https://github.com/o/r/pull/7",
      label: "#7",
      since: 4,
    },
    {
      source: "pulls",
      subject: "https://github.com/o/r/pull/8",
      label: "#8",
      since: 5,
      words: "merge it once green",
    },
  ]
  const latest = {
    turn: "u1",
    state: "done" as const,
    began: 3,
    note: "merges on green",
    into_wait: true,
  }
  const stands = { stand: "waits_on" } as const
  const listed = listedOf(thread({ latest, waits, stands }), "Claude")
  expect(listed).toMatchObject({
    mark: "rest",
    waitNote: "merges on green",
  })
  // Each with what its Agent meant to do, where it said (#3446).
  expect(listed.waitsOn).toEqual([
    { label: "#7", since: 4 },
    { label: "#8", since: 5, words: "merge it once green" },
  ])
  // Its mark is its engine's word, whatever the turn says (ADR 0169).
  const called = thread({
    latest: { ...latest, into_wait: false },
    stands: DONE,
  })
  expect(listedOf(called, "Claude").mark).toBe("done")
})

// ADR 0220: its row says which of its waits is news an Arc asked for.
test("an Arc's row tells the news it asked for from what it waits on", () => {
  const every = { source: "agents.tasks", subject: "person", since: 4 }
  const waits = [{ ...every, label: "every Task" }]
  const listed = listedOf(thread({ waits, stands: OPEN }), "Claude")
  expect(listed.waitsOn).toEqual([
    { label: "every Task", since: 4, news: true },
  ])
})

test("an Arc lists that it is one, its place among the Arcs, and its engine's count of unread messages; an ordinary Task says none of it (ADR 0187, decision 8; ADR 0227, decision 6)", () => {
  expect(listedOf(thread(), "Claude").arc).toBeUndefined()
  expect(listedOf(thread({ kind: "task", unread: 3 }), "Claude").arc).toBe(
    undefined
  )
  expect(listedOf(thread({ kind: "arc" }), "Claude").arc).toEqual({})
  expect(
    listedOf(thread({ kind: "arc", place: "18", unread: 3 }), "Claude").arc
  ).toEqual({ place: "18", unread: 3 })
})

test("the reader's own archive is distinct, and Close holds even after news (#3425)", () => {
  const own = thread({ hidden: { at: 5 } })
  expect(listedOf(own, "").archived).toBe("mine")
  const both = { ...own, archived: { at: 6, by: "anna" }, updated_at: 8 }
  expect(listedOf(both, "")).toMatchObject({
    archived: "closed",
    archivedAt: 6,
  })
})
