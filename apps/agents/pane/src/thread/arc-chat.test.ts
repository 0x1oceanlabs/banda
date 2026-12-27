import type { Event } from "@banda/contract"
import { expect, test } from "vitest"
import { agent, event, person } from "../testing"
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

/** Each line as a short word, a fold with what it holds. */
const shape = (lines: Line[]): unknown[] =>
  lines.map((line) =>
    line.kind === "item" || line.kind === "plan"
      ? line.item.id
      : line.kind === "fold"
        ? { fold: shape(line.lines) }
        : line.kind === "work"
          ? { work: line.items.map((item) => item.id) }
          : line.kind
  )

const talk = (...events: Event[]) =>
  shape(timeline(play(asked, started, ...events), "Claude", true))

test("an Arc's words come first and what it did is one line after them, with the files it changed inside (#5597)", () => {
  const turn = [call("a"), reply("r1"), edit("b"), reply("r2"), ended()]
  expect(talk(...turn)).toEqual([
    "m",
    "r2",
    { fold: ["a", "r1", "b", "changes"] },
  ])
  // A Task's stays over its reply, its files a card after it.
  expect(shape(timeline(play(asked, started, ...turn), "Claude"))).toEqual([
    "m",
    { fold: ["a", "r1", "b"] },
    "r2",
    "changes",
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

test("an Arc's turn that runs shows its lines in order; one that failed folds nothing; one with no words has its line alone", () => {
  const work = [call("a"), reply("r1"), edit("b")]
  expect(talk(...work)).toEqual(["m", "a", "r1", { work: ["b"] }])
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
  const theirs = (item: string) =>
    event(
      "message.steered",
      { item, turn: "u", text: "It is done.", images: [] },
      { author: { kind: "agent", id: "other" } }
    )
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
  const lines = shape(timeline(state, "Claude", true, id))
  // What it answered its Person stays, and its work is after its own words.
  expect(lines.indexOf("r1")).toBeGreaterThan(-1)
  expect(lines[lines.indexOf("r2") + 1]).toHaveProperty("fold")
})
