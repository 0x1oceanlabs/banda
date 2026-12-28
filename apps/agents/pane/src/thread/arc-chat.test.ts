import type { Event } from "@banda/contract"
import type { Later, TurnView } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { agent, event, person } from "../testing"
import { unreadOf } from "./arc-chat"
import { holds } from "./findIn"
import { pausedUntil } from "./Later"
import { apply, EMPTY } from "./state"
import { type Line, timeline } from "./timeline"

const play = (...events: Event[]) => events.reduce(apply, EMPTY)

const asked = event(
  "message.posted",
  { item: "m", turn: "u", text: "hi", images: [] },
  { author: person }
)
const started = event("turn.started", { turn: "u" })
const ended = (state = "done") => event("turn.ended", { turn: "u", state })
const reply = (item: string) =>
  event("reply.grew", { item, turn: "u", text: `Said ${item}.` })
const steer = (item: string) =>
  event(
    "message.steered",
    { item, turn: "u", text: "also this", images: [] },
    { author: person }
  )
const call = (item: string, more: object = {}) =>
  event("tool.started", {
    item,
    turn: "u",
    title: `Tool ${item}`,
    tool: "execute",
    status: "completed",
    content: [],
    ...more,
  })
const edit = (item: string) =>
  call(item, {
    tool: "edit",
    content: [{ kind: "diff", path: "/a.ts", old: "a\n", new: "b\n" }],
  })

/** Another Task's message, sent into the turn. */
const theirs = (item: string) =>
  event(
    "message.steered",
    { item, turn: "u", text: "It is done.", images: [] },
    { author: { kind: "agent", id: "other" } }
  )

/** Each line as a short word, a fold with what it holds. */
const shape = (lines: Line[]): unknown[] =>
  lines.map((line) =>
    line.kind === "looked"
      ? {
          looked: line.wakes.map(({ opener, lines }) => [
            opener?.id,
            ...shape(lines),
          ]),
          ...(line.more && { more: true }),
        }
      : line.kind === "letter"
        ? { letter: line.item.id, came: line.came }
        : line.kind === "item" || line.kind === "plan"
          ? line.item.id
          : line.kind === "fold"
            ? { fold: shape(line.lines) }
            : line.kind === "work"
              ? { work: line.items.map((item) => item.id) }
              : line.kind
  )

const talk = (...events: Event[]) =>
  shape(
    timeline(play(asked, started, ...events), "Claude", {
      self: SELF,
      arc: true,
    })
  )

test("an Arc's words come first and what it did is one line after them, with the files it changed inside (#5597)", () => {
  const turn = [call("a"), reply("r1"), edit("b"), reply("r2"), ended()]
  expect(talk(...turn)).toEqual([
    "m",
    "r2",
    { fold: ["a", "r1", "b", "changes"] },
  ])
  // A Task's are a card under its words, before that line (#5716).
  expect(shape(timeline(play(asked, started, ...turn), "Claude"))).toEqual([
    "m",
    "r2",
    "changes",
    { fold: ["a", "r1", "b"] },
  ])
})

test("what an Arc answers its Person in the middle of its work stays in sight, each part's work after its words (#5597)", () => {
  expect(
    talk(
      call("a"),
      steer("s1"),
      call("b"),
      reply("r1"),
      call("c"),
      reply("r2"),
      call("d"),
      reply("r3"),
      steer("s2"),
      ended()
    )
  ).toEqual([
    "m",
    // What it did until then said nothing: the line stands before them.
    { fold: ["a"] },
    "s1",
    "r1",
    "r3",
    { fold: ["b", "c", "r2", "d"] },
    "s2",
  ])
  expect(
    talk(
      steer("s1"),
      call("a"),
      reply("r1"),
      call("b"),
      steer("s2"),
      call("c"),
      reply("r2"),
      ended()
    )
  ).toEqual([
    "m",
    "s1",
    "r1",
    { fold: ["a", "b"] },
    "s2",
    "r2",
    { fold: ["c"] },
  ])
})

test("a Question an Arc asked stays where it was asked, before its last words and the line of its work", () => {
  expect(
    talk(
      call("a"),
      event("question.asked", {
        item: "q",
        turn: "u",
        title: "Which?",
        options: [],
        form: { fields: [] },
      }),
      event("question.answered", { item: "q", answer: { chosen: null } }),
      call("b"),
      reply("r"),
      ended()
    )
  ).toEqual(["m", "q", "r", { fold: ["a", "b"] }])
})

test("an Arc's turn that runs has its work in one line under its words; one that failed folds nothing; one with no words has its line alone", () => {
  const work = [call("a"), reply("r1"), edit("b")]
  expect(talk(...work)).toEqual(["m", "r1", { fold: ["a", "b"] }])
  expect(talk(...work, ended("failed"))).toEqual([
    "m",
    "a",
    "r1",
    "b",
    "changes",
    "ended",
  ])
  expect(talk(call("a"), ended("stopped"))).toEqual(["m", { fold: ["a"] }])
})

test("another Task's message sent into the turn is none of the Arc's words (#5597)", () => {
  const state = play(
    asked,
    started,
    steer("s1"),
    theirs("t1"),
    call("a"),
    reply("r1"),
    call("b"),
    reply("r2"),
    theirs("t2"),
    ended()
  )
  const { id } = agent as { id: string }
  const lines = shape(timeline(state, "Claude", { self: id, arc: true }))
  // What it answered its Person stays, and its work is after its own words.
  expect(lines.indexOf("r1")).toBeGreaterThan(-1)
  expect(lines[lines.indexOf("r2") + 1]).toHaveProperty("fold")
})

test("a Task's work stands under its own words, though another Task wrote into the turn after them (#5716)", () => {
  const state = play(
    asked,
    started,
    call("a"),
    reply("r1"),
    theirs("t1"),
    ended()
  )
  const { id } = agent as { id: string }
  const lines = shape(timeline(state, "Claude", { self: id }))
  expect(lines[lines.indexOf("r1") + 1]).toEqual({ fold: ["a"] })
})

test("the line of a turn that runs keeps its key as the turn ends, the message that asked for it no part of it (#5716)", () => {
  const runs = play(asked, started, call("a"), reply("r1"))
  const fold = (state: typeof runs) =>
    timeline(state, "Claude").find((line) => line.kind === "fold")
  expect(fold(runs)).toMatchObject({ live: {}, id: "fold-u" })
  expect(fold(apply(runs, ended()))).toMatchObject({ id: "fold-u" })
})

const { id: SELF } = agent as { id: string }
const OTHER = { author: { kind: "agent" as const, id: "other" } }

/** A turn that Banda's news `n` opened, which did `did` and ended; silent
 * unless it `says` something, `more` of its end. */
const wake = (
  n: string,
  did: () => Event[] = () => [],
  more: object = { silent: true }
) => [
  event("notice.posted", { item: n, turn: `u${n}`, text: `News ${n}.` }),
  event("turn.queued", { turn: `u${n}`, message: n, by_person: false }),
  event("turn.started", { turn: `u${n}` }),
  ...did(),
  event("turn.ended", { turn: `u${n}`, state: "done", ...more }),
]
const says = (item: string, turn: string) =>
  event("reply.grew", { item, turn, text: `Said ${item}.` })
const does = (item: string, turn: string) => call(item, { turn })
const quietly = (...events: Event[]) =>
  shape(timeline(play(...events), "Claude", { self: SELF, arc: true }))
const day = [asked, started, reply("r"), ended()]

test("turns in a row that left the Person nothing are one line, which holds what each did (#5644)", () => {
  expect(
    quietly(
      ...day,
      ...wake("n1", () => [does("a", "un1"), says("w", "un1")]),
      ...wake("n2"),
      // It speaks: the row ends before it, and the next begins anew.
      ...wake("n3", () => [says("r3", "un3")], {}),
      ...wake("n4")
    )
  ).toEqual([
    "m",
    "r",
    { looked: [["n1", "a", "w"], ["n2"]] },
    "n3",
    "r3",
    { looked: [["n4"]] },
  ])
  // A Task's talk has them as they are: to look in is an Arc's (#5716).
  const events = [
    ...day,
    ...wake("n1", () => [does("a", "un1"), does("b", "un1")]),
  ]
  expect(shape(timeline(play(...events), "Claude"))).toEqual([
    "m",
    "r",
    "n1",
    { fold: ["a", "b"] },
  ])
})

test("a wake that failed, runs still or says nothing of silence is no empty one (#5644)", () => {
  const failed = wake("n1", () => [does("a", "un1")], { state: "failed" })
  expect(quietly(...day, ...failed)).toEqual(["m", "r", "n1", "a", "ended"])
  const runs = wake("n1", () => [does("a", "un1")]).slice(0, -1)
  expect(quietly(...day, ...runs).slice(0, 3)).toEqual(["m", "r", "n1"])
  // An engine from before says none: nothing guesses it.
  expect(quietly(...day, ...wake("n1", () => [], {}))).toEqual(["m", "r", "n1"])
})

test("news that came while the Arc worked stands after what it said then, with what joined it (#5644)", () => {
  const came = event("notice.posted", { item: "n1", text: "News." })
  const queued = event("turn.queued", {
    turn: "un1",
    message: "n1",
    by_person: false,
  })
  expect(
    quietly(
      asked,
      started,
      came,
      queued,
      event("notice.posted", { item: "n2", text: "More.", agent: "Do it." }),
      // No news of the Agent's: its Person is to see it.
      event("notice.posted", { item: "n3", text: "A side chat changed a.ts." }),
      event("reply.grew", { item: "r", turn: "u", text: "Said." }),
      ended(),
      event("turn.started", { turn: "un1" }),
      event("turn.ended", { turn: "un1", state: "done", silent: true })
    )
  ).toEqual(["m", "n3", "r", { looked: [["n1", "n2"]] }])
})

test("what another Task wrote is a line that folds it, and with nothing said after it an empty wake (#5644)", () => {
  const letter = (item: string) => [
    event(
      "message.posted",
      {
        item,
        turn: `u${item}`,
        text: "It is done.",
        images: [],
        answers: true,
      },
      OTHER
    ),
    event("turn.queued", { turn: `u${item}`, message: item, by_person: false }),
    event("turn.started", { turn: `u${item}` }),
  ]
  const end = (item: string, more: object = {}) =>
    event("turn.ended", { turn: `u${item}`, state: "done", ...more })
  expect(
    quietly(
      ...day,
      ...letter("t1"),
      says("r1", "ut1"),
      end("t1"),
      ...letter("t2"),
      end("t2", { silent: true })
    )
  ).toEqual([
    "m",
    "r",
    { letter: "t1", came: true },
    "r1",
    { looked: [["t2"]] },
  ])
})

test("a row at the chat's start says that it may go on above, and Find opens it by what it holds (#5644)", () => {
  const state = {
    ...play(...wake("n1", () => [says("w", "un1")]), ...wake("n2")),
    earlier: "0",
  } as unknown as ReturnType<typeof play>
  const lines = timeline(state, "Claude", { self: SELF, arc: true })
  expect(shape(lines)).toEqual([{ looked: [["n1", "w"], ["n2"]], more: true }])
  expect(holds(lines[0]!, "news n2")).toBe(true)
  expect(holds(lines[0]!, "said w")).toBe(true)
  expect(holds(lines[0]!, "nowhere")).toBe(false)
})

test("what an Arc sent another Task is in the line of its work (#5644)", () => {
  const sent = event("message.sent", {
    item: "s",
    turn: "u",
    text: "Compare them.",
    to: { thread: "t9", title: "Compare" },
  })
  expect(talk(sent, reply("r"), ended())).toEqual(["m", "r", { fold: ["s"] }])
})

test("a message of an Arc that is held or came to nothing stays in sight, as a picture does in a turn that ended silent (#5644)", () => {
  const sent = (turn: string, state: string) =>
    event("message.sent", {
      item: "s",
      turn,
      to: { thread: "t", title: "Prices" },
      text: "Compare them.",
      state,
    })
  for (const state of ["held", "refused", "undelivered"])
    expect(
      talk(sent("u", state), call("a"), reply("r"), ended()),
      state
    ).toEqual(["m", "s", "r", { fold: ["a"] }])

  const held = wake("n1", () => [does("a", "un1"), sent("un1", "held")])
  const drawn = wake("n1", () => [
    does("a", "un1"),
    event("reply.grew", {
      item: "p",
      turn: "un1",
      text: "![rent](/work/rent.png)",
    }),
  ])
  for (const [events, id] of [
    [held, "s"],
    [drawn, "p"],
  ] as const) {
    const shown = quietly(...day, ...events)
    expect(shown).toContain(id)
    expect(shown).toContain("n1")
  }
  // What it said on its way is of its work there too (#5390).
  expect(
    quietly(
      ...day,
      ...wake("n1", () => [
        does("a", "un1"),
        sent("un1", "held"),
        says("w", "un1"),
      ])
    )
  ).toEqual(["m", "r", "n1", { fold: ["a", "w"] }, "s"])
})

test("a notice said while a silent turn ran is no part of it: its Agent has yet to read it (#5644)", () => {
  const shown = quietly(
    ...day,
    ...wake("n1", () => [event("notice.posted", { item: "n2", text: "More." })])
  )
  expect(shown).toEqual(["m", "r", { looked: [["n1"]] }, "n2"])
})

test("what an Arc made before it said a word stands under its first words, over the line of its work (#5644)", () => {
  const show = (item: string) =>
    event("visual.shown", { item, turn: "u", title: "March", height: 200 })
  expect(talk(call("a"), show("v1"), show("v2"), reply("r1"), ended())).toEqual(
    ["m", "r1", "v1", "v2", { fold: ["a"] }]
  )
  expect(
    talk(reply("r1"), show("v1"), call("a"), reply("r2"), ended())
  ).toEqual(["m", "r2", "v1", { fold: ["r1", "a"] }])
  // With no words of its own it stays where it was made.
  expect(talk(call("a"), show("v1"), ended())).toEqual([
    "m",
    { fold: ["a"] },
    "v1",
  ])
})

test("a message a Person wrote into an Arc's turn is unread until the turn has an entry after it (#5644)", () => {
  const unread = (...events: Event[]) => [
    ...unreadOf(play(asked, started, ...events), SELF),
  ]
  expect(unread()).toEqual([])
  expect(unread(call("a"), steer("s1"), steer("s2"))).toEqual(["s2", "s1"])
  expect(unread(call("a"), steer("s1"), call("b"))).toEqual([])
  expect(unread(call("a"), steer("s1"), call("b"), steer("s2"))).toEqual(["s2"])
  expect(unread(call("a"), steer("s1"), ended())).toEqual([])
  // Another Task's message is none of the Arc's work.
  const letter = event(
    "message.steered",
    { item: "t", text: "Done.", turn: "u" },
    OTHER
  )
  expect(unread(call("a"), steer("s1"), letter)).toEqual(["s1"])
})

test("an Arc's stopped turn is paused only while it is the one that goes on (#5644)", () => {
  const until = 9_000
  const stopped = {
    id: "u",
    can: { retry: true },
    failure: { class: "usage_limit" },
  } as unknown as TurnView
  const later = { at: 1, until, resume: "u" } as unknown as Later
  expect(pausedUntil(stopped, later, 5_000)).toBe(until)
  expect(pausedUntil(stopped, later, until)).toBeUndefined()
  expect(pausedUntil(stopped, undefined, 5_000)).toBeUndefined()
  const other = { ...later, resume: "w" } as unknown as Later
  expect(pausedUntil(stopped, other, 5_000)).toBeUndefined()
  // Another turn came after it: it goes on no more.
  const past = { ...stopped, can: { ...stopped.can, retry: false } }
  expect(pausedUntil(past, later, 5_000)).toBeUndefined()
})
