import type { Event } from "@banda/contract"
import type { Subagent, TurnView } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { event, person, subagent } from "../testing"
import { delegations, laneThread } from "./beside"
import { apply, EMPTY } from "./state"
import { NOTHING } from "./turns"
import {
  awaiting,
  did,
  didWords,
  doing,
  foldTitle,
  laneTimeline,
  type Line,
  thoughtTimes,
  timeline,
  workDetails,
  workOf,
} from "./timeline"

function play(...events: Event[]) {
  return events.reduce(apply, EMPTY)
}

const asked = (turn = "u", item = "m") =>
  event(
    "message.posted",
    { item, turn, text: "hi", images: [] },
    { author: person }
  )

const tool = (item: string, tool = "execute", turn = "u") =>
  event("tool.started", {
    item,
    turn,
    title: `Tool ${item}`,
    tool,
    status: "running",
    content: [],
  })

/** What a Person sends into the turn that runs, at `at`. */
const steer = (item: string, at: number) => ({
  ...event(
    "message.steered",
    { item, turn: "u", text: "also this", images: [] },
    { author: person }
  ),
  at,
})

const reply = (item: string, turn = "u") =>
  event("reply.grew", { item, turn, text: "Done." })

/** Each line as a short word, a fold or a line of work with what it holds. */
function shape(lines: Line[]): unknown[] {
  return lines.map((line) => {
    switch (line.kind) {
      case "item":
        return line.item.id
      case "work":
        return { work: line.items.map((item) => item.id) }
      case "subagents":
        return { subagents: line.items.map((item) => item.id) }
      case "fold":
        return { fold: shape(line.lines) }
      case "working":
        return line.doing ? `working, ${line.doing.kind}` : "working"
      case "at-work":
        return "at-work"
      case "back":
        return `back ${line.words}`
      case "ended":
        return `ended ${line.turn.state}`
      case "changes":
        return { changes: line.files.map((file) => file.path) }
      case "plan":
        return { plan: line.item.id }
    }
  })
}

test("a running turn's calls and thoughts are one line under its last words, in the order they happened (#5716)", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    event("thought.grew", { item: "t", turn: "u", text: "Hm" }),
    tool("a"),
    tool("b", "edit"),
    reply("r"),
    tool("c")
  )
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "r",
    { fold: ["t", "a", "b", "c"] },
  ])
  expect(timeline(state, "Claude").at(-1)).toMatchObject({
    live: { doing: { kind: "calling" } },
  })
})

test("the Task card keeps one live row as calls arrive, and it stays under a reply, with the key its fold takes (#5716)", () => {
  const single = play(asked(), event("turn.started", { turn: "u" }), tool("a"))
  const pair = apply(single, tool("b"))
  for (const [state, items, subject] of [
    [single, ["a"], "Tool a"],
    [pair, ["a", "b"], "Tool b"],
  ] as const) {
    const lines = timeline(state, "Claude")
    expect(shape(lines)).toEqual(["m", { fold: items }])
    expect(lines.at(-1)).toMatchObject({
      kind: "fold",
      id: "fold-u",
      live: {
        turn: { id: "u" },
        doing: { kind: "calling", said: { subject } },
      },
    })
  }
  const after = timeline(apply(pair, reply("r")), "Claude")
  expect(shape(after)).toEqual(["m", "r", { fold: ["a", "b"] }])
  expect(after[2]).toMatchObject({ id: "fold-u", live: { turn: { id: "u" } } })
  // As the turn ends, its fold stands there under the same key.
  const ended = timeline(
    [reply("r"), event("turn.ended", { turn: "u", state: "done" })].reduce(
      apply,
      pair
    ),
    "Claude"
  )
  expect(shape(ended)).toEqual(["m", "r", { fold: ["a", "b"] }])
  expect(ended[2]).toMatchObject({ id: "fold-u" })
  expect(ended[2]).not.toHaveProperty("live")
})

test("the Task opens a lone command directly until there is more to show", () => {
  const command = play(asked(), event("turn.started", { turn: "u" }), tool("a"))
  function details(state = command) {
    const line = timeline(state, "Claude")[1]
    if (line.kind !== "fold") throw Error("expected the turn's line of work")
    const opened = workDetails(line)
    return typeof opened === "string" ? opened : shape(opened)
  }
  const changed = (change: object) =>
    apply(command, event("tool.changed", { item: "a", ...change }))
  expect(details()).toBe("Tool a")
  expect(details(changed({ about: "Build" }))).toBe("Tool a")
  expect(details(changed({ status: "failed" }))).toEqual(["a"])
  expect(
    details(changed({ content: [{ kind: "text", text: "log" }] }))
  ).toEqual(["a"])
  expect(
    details(
      apply(
        command,
        event("tool.output", { item: "a", text: "ok", cut: false })
      )
    )
  ).toEqual(["a"])
  expect(details(apply(command, tool("b")))).toEqual(["a", "b"])
  // Only a page can mark a call as having more to read.
  const items = command.items.map((item) =>
    item.body.kind === "tool"
      ? { ...item, body: { ...item.body, more: true } }
      : item
  )
  expect(details({ ...command, items })).toEqual(["a"])
})

test("between calls the Task clock keeps the history without naming an idle call", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    event("tool.changed", { item: "a", status: "done" })
  )
  const lines = timeline(state, "Claude")
  expect(shape(lines)).toEqual(["m", { fold: ["a"] }])
  expect(lines.at(-1)).toMatchObject({ live: { turn: { id: "u" } } })
  expect(lines.at(-1)).not.toHaveProperty("live.doing")
})

test("the turn that runs says so at its live edge, after what it did", () => {
  const started = play(asked(), event("turn.started", { turn: "u" }))
  expect(shape(timeline(started, "Claude"))).toEqual(["m", "working"])
  const state = [tool("a"), tool("b")].reduce(apply, started)
  const lines = timeline(state, "Claude")
  expect(shape(lines)).toEqual(["m", { fold: ["a", "b"] }])
  expect(lines.at(-1)).toMatchObject({
    live: { doing: { kind: "calling" } },
  })
})

test("a turn that ended folds its work, and its last reply stays", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    reply("r1"),
    tool("b"),
    tool("c"),
    reply("r2"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  // Opened, it is one list: its lines of work open into their calls.
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "r2",
    { fold: ["a", "r1", "b", "c"] },
  ])
})

test("what a Person sent into a turn by Steer parts its fold, each part with its own time (ADR 0170)", () => {
  const state = play(
    asked(),
    { ...event("turn.started", { turn: "u" }), at: 1_000 },
    tool("a"),
    steer("s1", 41_000),
    tool("b"),
    tool("c"),
    // A part with no work stays open, as a turn with none does.
    steer("s2", 61_000),
    reply("r1"),
    steer("s3", 62_000),
    tool("d"),
    reply("r2"),
    // One sent after the last reply parts nothing.
    steer("s4", 70_000),
    { ...event("turn.ended", { turn: "u", state: "stopped" }), at: 71_000 }
  )
  const lines = timeline(state, "Claude")
  // While it ran, its one line had the key of the part that takes its
  // place, so one opened stays open (#5716).
  const live = timeline(
    {
      ...state,
      turns: state.turns.map((turn) => ({
        ...turn,
        state: "running" as const,
      })),
    },
    "Claude"
  ).find((line) => line.kind === "fold" && line.live)
  expect(live).toMatchObject({
    id: lines.findLast((line) => line.kind === "fold")!.id,
  })
  expect(shape(lines)).toEqual([
    "m",
    { fold: ["a"] },
    "s1",
    { fold: ["b", "c"] },
    "s2",
    "r1",
    "s3",
    "r2",
    { fold: ["d"] },
    "s4",
  ])
  const folds = lines.filter((line) => line.kind === "fold")
  // Only the last part says how the turn ended.
  expect(folds.map(foldTitle)).toEqual([
    "Worked for 40s",
    "Worked for 20s",
    "You stopped after 9s",
  ])
  expect(new Set(folds.map((line) => line.id)).size).toBe(3)
})

test("a turn stopped right after a steered message says so in its last part with work; one that waited keeps its parts' times in order", () => {
  const state = play(
    asked(),
    { ...event("turn.started", { turn: "u" }), at: 10_000 },
    tool("a"),
    // Written before the turn started, and sent into it later.
    steer("s1", 4_000),
    tool("b"),
    steer("s2", 30_000),
    { ...event("turn.ended", { turn: "u", state: "stopped" }), at: 40_000 }
  )
  const lines = timeline(state, "Claude")
  expect(shape(lines)).toEqual([
    "m",
    { fold: ["a"] },
    "s1",
    { fold: ["b"] },
    "s2",
  ])
  const folds = lines.filter((line) => line.kind === "fold")
  expect(folds.map(foldTitle)).toEqual([
    "Worked for 0s",
    "You stopped after 20s",
  ])
})

test("a turn stopped with a reason keeps its end in sight under its fold (#4744)", () => {
  const stopped = (reason?: string) =>
    play(
      asked(),
      { ...event("turn.started", { turn: "u" }), at: 1_000 },
      tool("a"),
      {
        ...event("turn.ended", { turn: "u", state: "stopped", reason }),
        at: 21_000,
      }
    )
  expect(shape(timeline(stopped(), "Claude"))).toEqual(["m", { fold: ["a"] }])
  const said = timeline(stopped("The plan was not approved."), "Claude")
  expect(shape(said)).toEqual(["m", { fold: ["a"] }, "ended stopped"])
})

test("a Visual stays out of its turn's fold, where the Agent showed it", () => {
  const visual = (item: string) =>
    event("visual.shown", {
      item,
      turn: "u",
      visual: `v-${item}`,
      title: "A mockup",
      height: 300,
    })
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    visual("v"),
    tool("b"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "r",
    "v",
    { fold: ["a", "b"] },
  ])
})

test("another Task's Question pointed at stays out of its turn's fold, and is no reply (#3493)", () => {
  const pointed = () =>
    event("reply.grew", {
      item: "q",
      turn: "u",
      text: "Pricing asks you a Question: answer it there.",
      points: { project: "p2", task: "t2", item: "x2" },
    })
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    pointed(),
    tool("b"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "q",
    "r",
    { fold: ["a", "b"] },
  ])
})

test("a reply that shows a picture stays out of its turn's fold, and the work after it still folds (#2361)", () => {
  const shown = (item: string) =>
    event("reply.grew", {
      item,
      turn: "u",
      text: "The mock:\n\n![the bar, dark](/shots/bar.png)",
    })
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    shown("p"),
    tool("b"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "p",
    "r",
    { fold: ["a", "b"] },
  ])
  // The turn's last reply: the work before it folds as before any other.
  const last = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    reply("r"),
    tool("b"),
    shown("p"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(last, "Claude"))).toEqual([
    "m",
    "p",
    { fold: ["a", "r", "b"] },
  ])
  // A picture named in code is words, and folds.
  const named = play(
    asked(),
    event("turn.started", { turn: "u" }),
    event("reply.grew", {
      item: "p",
      turn: "u",
      text: "I add `![the bar](/shots/bar.png)` to the page.",
    }),
    tool("a"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(named, "Claude"))).toEqual([
    "m",
    "r",
    { fold: ["p", "a"] },
  ])
})

test("what the Agent asked its Person to choose stays out of its turn's fold, after what it said before it asked; a permission folds (#2361)", () => {
  const choices = [{ id: "accept", name: "Submit", allows: true }]
  const form = [
    {
      id: "question_0",
      title: "Colour",
      required: false,
      secret: false,
      input: { kind: "choice", choices: [{ value: "Red", name: "Red" }] },
    },
  ]
  const answer = (item: string) =>
    event(
      "question.answered",
      { item, choice: choices[0].id },
      { author: person }
    )
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    reply("r0"),
    tool("a"),
    event("question.asked", { item: "p", turn: "u", title: "Run?", choices }),
    answer("p"),
    reply("r1"),
    tool("b"),
    event("question.asked", {
      item: "q",
      turn: "u",
      title: "Which colour?",
      choices,
      form,
    }),
    answer("q"),
    tool("c"),
    reply("r2"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "r1",
    "q",
    "r2",
    { fold: ["r0", "a", "p", "b", "c"] },
  ])
})

test("a picture the Agent took of the screen stays out of its turn's fold and of a line of work; another tool's picture folds as work does (ADR 0155, decision 5)", () => {
  const picture = (item: string, title: string) =>
    event("tool.started", {
      item,
      turn: "u",
      title,
      tool: "other",
      status: "done",
      content: [
        {
          kind: "image",
          image: { id: `i-${item}`, mime: "image/png", size: 1 },
        },
      ],
    })
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    picture("s", "mcp__banda__screen_shot"),
    tool("b"),
    picture("t", "mcp__banda__browser_screenshot"),
    reply("r")
  )
  // While the turn runs, it stands in its place, and the work is one
  // line under the words.
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "s",
    "r",
    { fold: ["a", "b", "t"] },
  ])
  const ended = apply(state, event("turn.ended", { turn: "u", state: "done" }))
  expect(shape(timeline(ended, "Claude"))).toEqual([
    "m",
    "s",
    "r",
    { fold: ["a", "b", "t"] },
  ])
  // A look that answered no picture, as one refused, is work.
  const refused = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    event("tool.started", {
      item: "s",
      turn: "u",
      title: "mcp__banda__screen_shot",
      tool: "other",
      status: "failed",
      content: [],
    }),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(refused, "Claude"))).toEqual([
    "m",
    "r",
    { fold: ["a", "s"] },
  ])
})

test("an Issue the Agent drafted stays out of its turn's fold, for its Person to send", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    event("issue.drafted", {
      item: "i",
      turn: "u",
      fingerprint: "f",
      title: "The bar is blank",
      body: "What I found.",
    }),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "r",
    "i",
    { fold: ["a"] },
  ])
})

test("what the Agent sent another Task stays out of its fold, in place of the calls that sent it; one that failed stays (ADR 0166, decision 11)", () => {
  const call = (item: string, title: string, status = "done") =>
    event("tool.started", {
      item,
      turn: "u",
      title,
      tool: "other",
      status,
      content: [],
    })
  const sent = (state: string) =>
    event("message.sent", {
      item: "e",
      turn: "u",
      to: { thread: "b", title: "Landing page copy" },
      text: "Which version?",
      state,
    })
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    call("s", "mcp__banda__send"),
    sent("held"),
    call("t", "mcp__banda__tell", "failed"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "e",
    "r",
    { fold: ["a", "t"] },
  ])
  // Given again, the same entry says how it stands now.
  const answered = apply(state, sent("answered"))
  const entry = answered.items.find((item) => item.id === "e")
  expect(entry?.body).toMatchObject({ kind: "sent", state: "answered" })
  // A turn Banda showed nothing of keeps its calls, as before.
  const before = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    call("s", "mcp__banda__send"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(before, "Claude"))).toEqual([
    "m",
    "r",
    { fold: ["a", "s"] },
  ])
})

test("the reply a turn in plan mode ended with is its plan", () => {
  const planning = { ...EMPTY, settings: { ...EMPTY.settings, plan: true } }
  const state = [
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" }),
    asked("v", "m2"),
    event("turn.started", { turn: "v" }),
    reply("r2", "v"),
    event("turn.ended", { turn: "v", state: "done" }),
  ].reduce(apply, planning)
  // Every plan stays a card, not only the latest.
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    { plan: "r" },
    { fold: ["a"] },
    "m2",
    { plan: "r2" },
  ])
  // Out of plan mode, a turn's reply is a reply.
  const replying = [
    asked("w", "m3"),
    event("turn.started", { turn: "w" }),
    reply("r3", "w"),
    event("turn.ended", { turn: "w", state: "done" }),
  ].reduce(apply, { ...state, settings: { ...state.settings, plan: false } })
  expect(shape(timeline(replying, "Claude")).slice(-2)).toEqual(["m3", "r3"])
})

test("what a turn that ended silent said on its way folds with its work, and is no plan (#5390)", () => {
  const planning = { ...EMPTY, settings: { ...EMPTY.settings, plan: true } }
  const silent = { turn: "u", state: "done", silent: true }
  const lines = [
    event(
      "message.posted",
      { item: "m", turn: "u", text: "hi", images: [], by_person: true },
      { author: person }
    ),
    event("turn.started", { turn: "u" }),
    reply("r"),
    tool("a"),
    event("turn.ended", silent),
  ].reduce(apply, planning)
  expect(shape(timeline(lines, "Claude"))).toEqual(["m", { fold: ["r", "a"] }])
})

test("a plan the Agent asked to carry out is in its Question, not its reply", () => {
  const planning = { ...EMPTY, settings: { ...EMPTY.settings, plan: true } }
  const choices = [{ id: "yes", name: "Yes", allows: true, always: false }]
  const state = [
    asked(),
    event("turn.started", { turn: "u" }),
    event("question.asked", {
      item: "q",
      turn: "u",
      title: "Approve Plan",
      choices,
      plan: "# Plan",
    }),
    event("question.answered", { item: "q", choice: "yes" }),
    tool("a"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" }),
  ].reduce(apply, planning)
  // It stays in sight when the work before the reply folds.
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "q",
    "r",
    { fold: ["a"] },
  ])
})

test("a turn with no work, or one that failed, does not fold", () => {
  const plain = play(
    asked(),
    event("turn.started", { turn: "u" }),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(plain, "Claude"))).toEqual(["m", "r"])
  const failed = play(
    asked("v", "n"),
    event("turn.started", { turn: "v" }),
    tool("a", "execute", "v"),
    tool("b", "execute", "v"),
    event("turn.ended", { turn: "v", state: "failed" })
  )
  expect(shape(timeline(failed, "Claude"))).toEqual([
    "n",
    { work: ["a", "b"] },
    "ended failed",
  ])
})

test("a stopped turn says it stopped once: in its fold", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    tool("b"),
    event("turn.ended", { turn: "u", state: "stopped" })
  )
  expect(shape(timeline(state, "Claude"))).toEqual(["m", { fold: ["a", "b"] }])
  // With no work to fold, its own line says it.
  const quiet = play(
    asked("v", "n"),
    event("turn.started", { turn: "v" }),
    event("turn.ended", { turn: "v", state: "stopped" })
  )
  expect(shape(timeline(quiet, "Claude"))).toEqual(["n", "ended stopped"])
})

/** A tool call that ended: done, or with the exit `code` it gives. */
const ran = (item: string, kind = "execute", code?: number, turn = "u") => [
  tool(item, kind, turn),
  event("tool.changed", {
    item,
    status: code ? "failed" : "done",
    ...(code !== undefined && { exit: { code } }),
  }),
]

const edited = (item: string, path: string, old: string | undefined) =>
  event("tool.started", {
    item,
    turn: "u",
    title: `Edit ${path}`,
    tool: "edit",
    status: "done",
    content: [{ kind: "diff", path, old, new: "one\ntwo\n" }],
  })

test("work says every kind it acted by, what failed, and the lines it changed", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    event("thought.grew", { item: "t", turn: "u", text: "Hm" }),
    ...ran("r", "read"),
    ...ran("a"),
    ...ran("b", "execute", 1),
    edited("e1", "/a.ts", "one\n"),
    edited("e2", "/a.ts", "one\n"),
    edited("e3", "/b.ts", undefined),
    ...ran("c")
  )
  const done = did(state.items, "done")
  // Reads and thoughts go unsaid beside what it changed; a file edited
  // twice is one file.
  expect(didWords(done)).toBe("ran 3 commands (1 failed), edited 2 files")
  expect(done).toMatchObject({ added: 3, removed: 0 })
})

test("work that only looked says the two kinds it did most", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    ...ran("s", "search"),
    ...ran("a", "read"),
    ...ran("b", "read"),
    ...ran("f", "fetch")
  )
  expect(didWords(did(state.items, "done"))).toBe("read 2 files, searched once")
  const thought = play(
    asked("v", "n"),
    event("turn.started", { turn: "v" }),
    event("thought.grew", { item: "t", turn: "v", text: "Hm" })
  )
  expect(didWords(did(thought.items))).toBe("thought")
})

test("work in the turn that runs counts what has ended; a stop is no failure", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    ...ran("a", "read"),
    tool("b")
  )
  expect(didWords(did(state.items, "running"))).toBe("read a file")
  // Its Person stopped it while the command ran.
  const stopped = [
    event("tool.changed", {
      item: "b",
      status: "failed",
      exit: { signal: "SIGTERM" },
    }),
    event("turn.ended", { turn: "u", state: "stopped" }),
  ].reduce(apply, state)
  expect(didWords(did(stopped.items, "stopped"))).toBe("ran a command")
})

test("the live line says what the turn does now", () => {
  const state = play(asked(), event("turn.started", { turn: "u" }), tool("a"))
  const turn = state.turns[0]
  expect(doing(state, turn)).toEqual({
    kind: "calling",
    said: { verb: "Running", subject: "Tool a" },
    since: state.items.at(-1)!.at,
  })
  // A call that ended leaves it working, with nothing to name.
  const ended = apply(
    state,
    event("tool.changed", { item: "a", status: "done" })
  )
  expect(doing(ended, turn)).toBeUndefined()
  const thinking = apply(
    ended,
    event("thought.grew", { item: "t", turn: "u", text: "Hm" })
  )
  expect(doing(thinking, turn)).toEqual({ kind: "thinking" })
})

test("a call that waits for its Person's answer waits for you", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    event("tool.started", {
      item: "a",
      turn: "u",
      title: "pnpm test",
      tool: "execute",
      status: "pending",
      content: [],
    }),
    event("question.asked", {
      item: "q",
      turn: "u",
      title: "Allow pnpm test?",
      choices: [{ id: "yes", name: "Allow", allows: true, always: false }],
    })
  )
  expect(doing(state, state.turns[0])).toEqual({ kind: "asking" })
  expect([...awaiting(state)]).toEqual(["a"])
  const answered = apply(
    state,
    event("question.answered", { item: "q", choice: "yes" })
  )
  expect([...awaiting(answered)]).toEqual([])
})

test("a thought took until the next thing its turn did, or until the turn ended", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    event("thought.grew", { item: "t1", turn: "u", text: "Hm" }),
    tool("a"),
    event("thought.grew", { item: "t2", turn: "u", text: "So" })
  )
  const at = (id: string) => state.items.find((item) => item.id === id)!.at
  expect(thoughtTimes(state)).toEqual(new Map([["t1", at("a") - at("t1")]]))
  const ended = apply(state, event("turn.ended", { turn: "u", state: "done" }))
  const end = ended.turns[0].ended!
  expect(thoughtTimes(ended).get("t2")).toBe(end - at("t2"))
})

test("a folded turn says how long it took, or that a Person stopped it", () => {
  expect(foldTitle({ took: 65_000, stopped: false })).toBe("Worked for 1m 05s")
  expect(foldTitle({ stopped: false })).toBe("Worked")
  expect(foldTitle({ took: 8000, stopped: true })).toBe("You stopped after 8s")
  expect(foldTitle({ stopped: true })).toBe("You stopped it")
  // One whose end says why may not be its Person's Stop (#4744).
  const declined = { reason: "The plan was not approved." }
  expect(foldTitle({ took: 8000, stopped: true, turn: declined })).toBe(
    "Stopped after 8s"
  )
})

test("a turn that ended and changed files says which, in a card after its reply, before its fold", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    event("tool.started", {
      item: "e",
      turn: "u",
      title: "Edit a.md",
      tool: "edit",
      status: "done",
      content: [{ kind: "diff", path: "/a.md", old: "one\n", new: "two\n" }],
    }),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "r",
    { changes: ["/a.md"] },
    { fold: ["e"] },
  ])
})

test("a sub-agent's Question leaves the Agent's call that waits unmarked", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    event("tool.started", {
      item: "a",
      turn: "u",
      title: "pnpm test",
      tool: "execute",
      status: "pending",
      content: [],
    }),
    event("question.asked", {
      item: "q",
      turn: "u",
      sub: "l",
      title: "Allow pnpm lint?",
      choices: [{ id: "yes", name: "Allow", allows: true, always: false }],
    })
  )
  // Its call is in its lane; the Agent's waits for something else.
  expect([...awaiting(state)]).toEqual([])
})

test("a turn's changes count its sub-agents' edits; its work says the Agent's own", () => {
  const lane = {
    id: "l",
    turn: "u",
    title: "Explore",
    state: "running",
    can_stop: true,
    started: 1,
  }
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    event("subagent.started", { item: "s", subagent: lane }),
    event("tool.started", {
      item: "le",
      turn: "u",
      sub: "l",
      title: "Edit b.md",
      tool: "edit",
      status: "done",
      content: [{ kind: "diff", path: "/b.md", old: "x\n", new: "y\n" }],
    }),
    edited("e", "/a.md", undefined),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  expect(state.edits.map((item) => item.id)).toEqual(["le"])
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    "s",
    "r",
    { changes: ["/b.md", "/a.md"] },
    { fold: ["e"] },
    "at-work",
  ])
  expect(didWords(did(state.items, "done"))).toBe("edited a file")
})

/** Sub-agent `id` of turn `turn` starting, its anchor `item`. */
const started = (item: string, id: string, turn = "u") =>
  event("subagent.started", {
    item,
    subagent: {
      id,
      turn,
      title: `Lane ${id}`,
      state: "running",
      can_stop: true,
      started: 1,
    },
  })

/** Sub-agent `sub` asks its Person. */
const subAsks = (item: string, sub: string, turn = "u") =>
  event("question.asked", {
    item,
    turn,
    sub,
    title: `Allow ${sub}?`,
    choices: [{ id: "yes", name: "Allow", allows: true, always: false }],
  })

test("in the chat a sub-agent's Question stands after what came before it, and parts no group; answered, it goes", () => {
  const at = (event: Event, time: number): Event => ({ ...event, at: time })
  const asking = play(
    at(asked(), 1),
    at(event("turn.started", { turn: "u" }), 1),
    at(started("s1", "a"), 2),
    at(subAsks("q", "a"), 3),
    at(started("s2", "b"), 4),
    at(reply("r"), 5)
  )
  expect(shape(timeline(asking, "Claude"))).toEqual([
    "m",
    { subagents: ["s1", "s2"] },
    "q",
    "r",
    "working, subagents",
  ])
  const done = apply(
    asking,
    event("question.answered", { item: "q", choice: "yes" }, { author: person })
  )
  expect(shape(timeline(done, "Claude"))).not.toContain("q")
})

test("in the chat a Question that outlives its turn stands out of its fold until it is answered", () => {
  const ended = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    event("question.asked", {
      item: "q",
      turn: "u",
      title: "Which?",
      app: "agents.asks",
      choices: [{ id: "accept", name: "Submit", allows: true, always: false }],
    }),
    tool("b"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  const inChat = shape(timeline(ended, "Claude"))
  expect(inChat).toContain("q")
  expect(inChat).toContainEqual({ fold: ["a", "b"] })
  const answered = apply(
    ended,
    event(
      "question.answered",
      { item: "q", choice: "accept" },
      { author: person }
    )
  )
  expect(shape(timeline(answered, "Claude"))).toContainEqual({
    fold: ["a", "b"],
  })
  // Answered, its line stands in the chat, out of the fold (#3439).
  expect(shape(timeline(answered, "Claude"))).toContain("q")
  // The message that told the Agent the answer is that line: it is left
  // out. One that names no Question, as an older engine wrote, stays.
  const told = (question?: string) =>
    [
      event(
        "message.posted",
        {
          item: "m2",
          turn: "u2",
          text: "Submit",
          images: [],
          ...(question && { question }),
        },
        { author: person }
      ),
      event("turn.started", { turn: "u2" }),
    ].reduce(apply, answered)
  expect(shape(timeline(told("q"), "Claude"))).not.toContain("m2")
  expect(shape(timeline(told(), "Claude"))).toContain("m2")
  expect(shape(timeline(told("gone"), "Claude"))).toContain("m2")
})

test("an answer no line says stays: a Harness's Question with no form folds, and its message is what says it (#3439)", () => {
  const choices = [{ id: "yes", name: "Yes", allows: true, always: false }]
  const answered = play(
    asked(),
    event("turn.started", { turn: "u" }),
    reply("r0"),
    tool("a"),
    event("question.asked", { item: "p", turn: "u", title: "Run?", choices }),
    event("question.asked", {
      item: "q",
      turn: "u",
      title: "Which?",
      app: "agents.asks",
      choices: [{ id: "accept", name: "Submit", allows: true, always: false }],
    }),
    tool("b"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" }),
    event(
      "question.answered",
      { item: "p", choice: "yes" },
      { author: person }
    ),
    event(
      "question.answered",
      { item: "q", choice: "accept" },
      { author: person }
    ),
    event(
      "message.posted",
      { item: "m2", turn: "u2", text: "Yes", images: [], question: "p" },
      { author: person }
    ),
    event("turn.started", { turn: "u2" })
  )
  const lines = shape(timeline(answered, "Claude"))
  expect(lines).toContain("m2")
  expect(lines).toContain("q")
  // An App's Question is no answer to what was said before it: that
  // stays in the fold.
  expect(lines).not.toContain("r0")
})

test("consecutive sub-agents of one turn are one group, and a lone one is its row", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    started("s1", "a"),
    // A Question between them follows the whole group.
    subAsks("q", "a"),
    started("s2", "b"),
    started("s3", "c"),
    reply("r"),
    started("s4", "d"),
    event("thought.grew", { item: "t", turn: "u", text: "Hm" }),
    started("s5", "e")
  )
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    { subagents: ["s1", "s2", "s3"] },
    "q",
    "r",
    "s4",
    "s5",
    { fold: ["t"] },
  ])
  const group = timeline(state, "Claude")[1]
  expect(group).toMatchObject({
    kind: "subagents",
    id: "subagents-s1",
    turn: "u",
  })
})

test("sub-agents of two turns are two lines, and stay out of a finished turn's fold", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    tool("a"),
    started("s1", "a"),
    started("s2", "b"),
    tool("b"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" }),
    asked("v", "n"),
    event("turn.started", { turn: "v" }),
    started("s3", "c", "v")
  )
  expect(shape(timeline(state, "Claude"))).toEqual([
    "m",
    { subagents: ["s1", "s2"] },
    "r",
    { fold: ["a", "b"] },
    "n",
    "s3",
    "working, subagents",
  ])
})

test("a sub-agent's Question appears in the chat while its Agent waits on the lane", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    started("s", "a"),
    tool("c"),
    subAsks("q", "a")
  )
  const lines = timeline(state, "Claude")
  expect(shape(lines)).toEqual(["m", "s", "q", { fold: ["c"] }])
  expect(lines.at(-1)).toMatchObject({ live: { doing: { kind: "subagents" } } })
  const turn = state.turns[0]
  expect(doing(state, turn)).toEqual({
    kind: "subagents",
    words: "Waiting on Lane a",
  })
  // The Agent's own Question still waits for you.
  const own = apply(
    state,
    event("question.asked", {
      item: "p",
      turn: "u",
      title: "Allow pnpm c?",
      choices: [],
    })
  )
  expect(doing(own, own.turns[0])).toEqual({ kind: "asking" })
})

test("the work line counts the Agent's own work, not its sub-agents'", () => {
  const laneCall = (item: string) =>
    event("tool.started", {
      item,
      turn: "u",
      sub: "a",
      title: `Read ${item}`,
      tool: "read",
      status: "done",
      content: [],
    })
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    event("thought.grew", { item: "t", turn: "u", text: "Hm" }),
    started("s", "a"),
    laneCall("x"),
    laneCall("y"),
    tool("a"),
    event("tool.changed", { item: "a", status: "done" }),
    tool("b"),
    event("tool.changed", { item: "b", status: "done" }),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  const lines = timeline(state, "Claude")
  expect(shape(lines)).toEqual([
    "m",
    "s",
    "r",
    { fold: ["t", "a", "b"] },
    "at-work",
  ])
  const fold = lines[3] as Extract<Line, { kind: "fold" }>
  expect(didWords(did(workOf(fold.lines), "done"))).toBe("ran 2 commands")
})

test("the sub-agents' words win over the parent's own calls and thoughts", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    started("s1", "a"),
    started("s2", "b")
  )
  const turn = state.turns[0]
  const both = { kind: "subagents", words: "2 sub-agents at work" }
  // Codex's parent waits on its children with a `wait` call of its own.
  const waiting = apply(state, tool("wait", "other"))
  expect(doing(waiting, turn)).toEqual(both)
  const thinking = apply(
    state,
    event("thought.grew", { item: "t", turn: "u", text: "Hm" })
  )
  expect(doing(thinking, turn)).toEqual(both)
  // Once they ended, it says what it does itself again.
  const ended = (subagent: string) =>
    event("subagent.ended", { subagent, turn: "u", state: "done", ended: 9 })
  const back = [ended("a"), ended("b")].reduce(apply, waiting)
  expect(doing(back, turn)?.kind).toBe("calling")
})

test("the parent's own Question comes before its sub-agents' words", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    started("s", "a"),
    event("question.asked", {
      item: "p",
      turn: "u",
      title: "Allow pnpm c?",
      choices: [],
    })
  )
  expect(doing(state, state.turns[0])).toEqual({ kind: "asking" })
})

test("sub-agents at work after the turn keep a live line with no clock at the Thread's end", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    started("s", "a"),
    tool("c"),
    event("tool.changed", { item: "c", status: "done" }),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  const lines = timeline(state, "Claude")
  expect(shape(lines)).toEqual(["m", "s", "r", { fold: ["c"] }, "at-work"])
  // No turn in it, so nothing for a clock to count from.
  expect(lines.at(-1)).toEqual({
    kind: "at-work",
    words: "1 sub-agent at work",
    then: "Claude goes on when it ends",
  })

  const over = apply(
    state,
    event("subagent.ended", {
      subagent: "a",
      turn: "u",
      state: "done",
      ended: 9,
    })
  )
  expect(shape(timeline(over, "Claude"))).toEqual([
    "m",
    "s",
    "r",
    { fold: ["c"] },
  ])
})

test("a new turn takes the live line while sub-agents of the last one still work", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    started("s", "a"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" }),
    asked("v", "n"),
    event("turn.started", { turn: "v" })
  )
  const kinds = timeline(state, "Claude").map((line) => line.kind)
  expect(kinds).toContain("working")
  expect(kinds).not.toContain("at-work")
  // The new turn says what it does itself: it is not waiting on them.
  const calling = apply(state, tool("c", "execute", "v"))
  const turn = calling.turns[1]
  expect(doing(state, turn)).toBeUndefined()
  expect(doing(calling, turn)).toMatchObject({
    kind: "calling",
    said: { verb: "Running", subject: "Tool c" },
  })
  // Its own sub-agent's words win again, and count only its own.
  const own = apply(calling, started("s2", "b", "v"))
  expect(doing(own, own.turns[1])).toEqual({
    kind: "subagents",
    words: "Waiting on Lane b",
  })
})

/** A lane's items as its Pane draws them: one turn, as long as it worked
 * (`laneThread`), in `state`. */
function laneOf(state: TurnView["state"], ...events: Event[]) {
  const turn: TurnView = {
    id: "u",
    message: "",
    state,
    started: 0,
    can: NOTHING,
  }
  return { ...play(...events), turns: [turn] }
}

test("a sub-agent's lane has no clock, and its call that runs comes last", () => {
  const state = laneOf(
    "running",
    event("thought.grew", { item: "t", turn: "u", text: "Hm" }),
    ...ran("a", "read"),
    reply("r1"),
    tool("b", "read"),
    ...ran("c", "search")
  )
  // "Reading b" shimmers last, alone; what is left of its line of work
  // stays where it was.
  expect(shape(laneTimeline(state))).toEqual([
    { work: ["t", "a"] },
    "r1",
    "c",
    "b",
  ])
  // The Thread's own has its clock at its end.
  expect(timeline(state, "Claude").at(-1)).toMatchObject({
    kind: "fold",
    live: { turn: { id: "u", state: "running" } },
  })
})

test("a sub-agent's lane that ended folds as a turn does, with no line of how it ended", () => {
  const work = [...ran("a", "read"), ...ran("b", "read"), reply("r")]
  expect(shape(laneTimeline(laneOf("done", ...work)))).toEqual([
    { fold: ["a", "b"] },
    "r",
  ])
  // Its status bar says it failed, or was cut short.
  for (const state of ["failed", "interrupted"] as const) {
    const lane = laneOf(state, ...work)
    expect(shape(laneTimeline(lane))).toEqual([{ work: ["a", "b"] }, "r"])
    expect(shape(timeline(lane, "Claude"))).toContain(`ended ${state}`)
  }
  // One stopped is not a turn its Person stopped, which folds as "You
  // stopped": its work stays open, as one cut short.
  const stopped = laneOf("stopped", ...work)
  expect(shape(laneTimeline(stopped))).toEqual([{ work: ["a", "b"] }, "r"])
  expect(shape(timeline(stopped, "Claude"))).toContainEqual({
    fold: ["a", "b"],
  })
})

/** Sub-agent `l`'s lane as its Pane draws it (`laneThread`), its entries
 * from `events`, as it stands in `state`. */
function delegated(state: Subagent["state"], ...events: Event[]) {
  const lane = subagent("l", {
    state,
    started: 0,
    ...(state !== "running" && { ended: 999 }),
  })
  const { items } = play(...events)
  const read = { at: 0, thread: "t", subagent: lane, items, subagents: [] }
  return laneThread(EMPTY, read)
}

/** What its parent wrote to `l` after its brief, with `text` or none. */
const wrote = (item: string, text?: string) =>
  event("subagent.messaged", {
    item,
    turn: "u",
    subagent: "l",
    ...(text !== undefined && { text }),
  })

test("each message with words to a sub-agent after its brief starts a turn of its Pane, which folds only its own work", () => {
  const work = [
    ...ran("a", "read"),
    reply("r1"),
    wrote("w", "Read it once more."),
    ...ran("b", "read"),
    reply("r2"),
  ]
  const done = delegated("done", ...work)
  // Both replies show; each fold holds its own work; "Claude wrote" stays
  // between them.
  expect(shape(laneTimeline(done))).toEqual([
    { fold: ["a"] },
    "r1",
    "w",
    { fold: ["b"] },
    "r2",
  ])
  const [first, second] = done.turns
  expect(done.turns).toHaveLength(2)
  // The first ended with its last entry; the second is the sub-agent's.
  expect(first).toMatchObject({ id: "u", message: "", state: "done" })
  expect(first.ended).toBe(done.items.find((one) => one.id === "r1")?.at)
  expect(second).toMatchObject({
    id: "u:w",
    message: "w",
    state: "done",
    ended: 999,
  })
  // The first turn's entries stay the objects they were; the second's
  // carry its ID.
  const { items } = play(...work)
  const lane = subagent("l", { state: "done", started: 0, ended: 999 })
  const again = delegations(lane, items)
  expect(delegations(lane, items)).toBe(again)
  expect(again.items[0]).toBe(items[0])
  expect(again.items.map((one) => one.turn)).toEqual([
    "u",
    "u",
    "u:w",
    "u:w",
    "u:w",
  ])
  // While it works again, its first delegation stays folded.
  expect(shape(laneTimeline(delegated("running", ...work)))).toEqual([
    { fold: ["a"] },
    "r1",
    "w",
    "b",
    "r2",
  ])
})

test("a message with no words, queued for a sub-agent at work, starts no turn of its Pane", () => {
  const lane = delegated(
    "done",
    ...ran("a", "read"),
    reply("r1"),
    wrote("q"),
    ...ran("b", "read"),
    reply("r2")
  )
  expect(lane.turns).toHaveLength(1)
  expect(lane.turns[0]).toMatchObject({ id: "u", message: "", ended: 999 })
  expect(shape(laneTimeline(lane))).toEqual([
    { fold: ["a", "r1", "b"] },
    "q",
    "r2",
  ])
})

/** Crew `w` of turn `u`, as it starts: Scan, then Fix. */
const crewStarted = (item = "k") =>
  event("crew.started", {
    item,
    crew: {
      id: "w",
      turn: "u",
      title: "audit-routes",
      phases: [
        { index: 1, title: "Scan" },
        { index: 2, title: "Fix" },
      ],
      agents: [],
      state: "working",
      started: 0,
    },
  })

const crewAgents = (...states: string[]) =>
  event("crew.progressed", {
    crew: "w",
    agents: states.map((state, at) => ({
      index: at + 1,
      label: `fix ${at + 1}`,
      phase: 2,
      state,
      attempt: 1,
      started: 10 + at,
    })),
  })

test("a Crew names itself on the live line during its turn, and after it with who goes on", () => {
  const during = play(
    asked(),
    event("turn.started", { turn: "u" }),
    crewStarted(),
    crewAgents("done", "running")
  )
  expect(doing(during, during.turns[0])).toEqual({
    kind: "subagents",
    words: "Crew audit-routes · Fix 1/2",
  })
  const after = apply(during, event("turn.ended", { turn: "u", state: "done" }))
  const lines = timeline(after, "Claude")
  expect(shape(lines)).toEqual(["m", "k", "at-work"])
  expect(lines.at(-1)).toEqual({
    kind: "at-work",
    words: "Crew audit-routes is at work · Fix 1/2",
    then: "Claude goes on when it ends",
    crew: true,
  })
})

test("a Crew that ends after its turn comes back in the place of Claude's going on by itself", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    crewStarted(),
    event("turn.ended", { turn: "u", state: "done" }),
    crewAgents("done", "done")
  )
  const ended = apply(
    state,
    event("crew.ended", { crew: "w", turn: "u", state: "done", ended: 1e12 })
  )
  // Ended, and Claude not yet on with it: at the end, no one named.
  expect(shape(timeline(ended, "Claude"))).toEqual([
    "m",
    "k",
    expect.stringMatching(/^back Crew audit-routes finished · /),
  ])
  const went = [
    event("notice.posted", {
      item: "n",
      turn: "v",
      text: "Claude went on by itself.",
    }),
    event("turn.queued", { turn: "v", message: "n" }),
    event("turn.started", { turn: "v" }),
    reply("r", "v"),
    event("crew.progressed", { crew: "w", went_on: "v" }),
  ].reduce(apply, ended)
  const lines = timeline(went, "Claude")
  expect(shape(lines)).toEqual([
    "m",
    "k",
    expect.stringMatching(/^back Crew audit-routes finished/),
    "r",
    "working",
  ])
  expect(lines[2]).toMatchObject({ then: "Claude went on by itself" })
})

test("a sub-agent that ends after its turn comes back as one line", () => {
  const state = play(
    asked(),
    event("turn.started", { turn: "u" }),
    started("s", "a"),
    reply("r"),
    event("turn.ended", { turn: "u", state: "done" })
  )
  const over = apply(
    state,
    event("subagent.ended", {
      subagent: "a",
      turn: "u",
      state: "done",
      ended: 1e12,
    })
  )
  expect(shape(timeline(over, "Claude"))).toEqual([
    "m",
    "s",
    "r",
    "back Lane a finished",
  ])
  // Set to work again long after its turn, which is on a page not read
  // yet, it comes back all the same (#5307); one that ended before what
  // is read is said there.
  const paged = { ...over, turns: [], earlier: "m" }
  expect(shape(timeline(paged, "Claude"))).toContain("back Lane a finished")
  const long = over.subagents.map((one) => ({ ...one, ended: -1 }))
  expect(
    shape(timeline({ ...paged, subagents: long }, "Claude"))
  ).not.toContain("back Lane a finished")
})
