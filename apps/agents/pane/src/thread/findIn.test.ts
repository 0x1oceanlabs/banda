import type { Event } from "@banda/contract"
import { expect, test } from "vitest"
import { event, person, subagent as lane } from "../testing"
import { apply, EMPTY } from "./state"
import { folds, holds } from "./findIn"
import { byId } from "./subagents"
import { timeline } from "./timeline"

test("a folded turn holds the words its work shows, in any case", () => {
  const state = [
    event(
      "message.posted",
      { item: "m", turn: "u", text: "hi", images: [] },
      { author: person }
    ),
    event("turn.started", { turn: "u" }),
    event("thought.grew", { item: "t", turn: "u", text: "Read the Notes" }),
    event("tool.started", {
      item: "a",
      turn: "u",
      title: "Run the tests",
      tool: "execute",
      status: "completed",
      content: [],
    }),
    event("reply.grew", { item: "r", turn: "u", text: "Done." }),
    event("turn.ended", { turn: "u", state: "done" }),
  ].reduce(apply, EMPTY)
  const fold = timeline(state, "Claude").find((line) => line.kind === "fold")!
  expect(holds(fold, "notes")).toBe(true)
  expect(holds(fold, "TESTS")).toBe(true)
  // The reply stays outside the fold.
  expect(holds(fold, "done")).toBe(false)
  expect(holds(fold, "")).toBe(false)
})

test("Find reads what a tool call read, changed and printed, and a thought's text, and says which entry folds it", () => {
  const state = [
    event(
      "message.posted",
      { item: "m", turn: "u", text: "hi", images: [] },
      { author: person }
    ),
    event("turn.started", { turn: "u" }),
    event("thought.grew", { item: "t", turn: "u", text: "Read the Notes" }),
    event("tool.started", {
      item: "a",
      turn: "u",
      title: "Run the tests",
      tool: "execute",
      status: "completed",
      content: [
        { kind: "text", text: "3 Passed" },
        { kind: "diff", path: "src/keys.ts", old: "let was", new: "const now" },
      ],
    }),
    event("tool.output", { item: "a", text: "error: Disk full", cut: false }),
    event("reply.grew", { item: "r", turn: "u", text: "Done." }),
    event("turn.ended", { turn: "u", state: "done" }),
  ].reduce(apply, EMPTY)
  const fold = timeline(state, "Claude").find((line) => line.kind === "fold")!
  for (const words of [
    "passed",
    "KEYS.ts",
    "let was",
    "const now",
    "disk full",
  ])
    expect(holds(fold, words), words).toBe(true)
  const item = (id: string) => state.items.find((one) => one.id === id)!
  // The call opens for what it folds, not for its own line's words.
  expect(folds(item("a"), "disk FULL")).toBe(true)
  expect(folds(item("a"), "run the tests")).toBe(false)
  expect(folds(item("t"), "notes")).toBe(true)
  expect(folds(item("r"), "done")).toBe(false)
  expect(folds(item("a"), "")).toBe(false)
  // One or two letters open nothing: they are in nearly every output.
  expect(folds(item("a"), "di")).toBe(false)
})

test("a command its line says by its purpose is found by that purpose, and opens for its command", () => {
  const state = [
    event(
      "message.posted",
      { item: "m", turn: "u", text: "test it", images: [] },
      { author: person }
    ),
    event("turn.started", { turn: "u" }),
    event("tool.started", {
      item: "a",
      turn: "u",
      title: "cd /tmp/app && pnpm test",
      about: "Run the tests",
      tool: "execute",
      status: "completed",
      content: [],
    }),
    event("reply.grew", { item: "r", turn: "u", text: "Done." }),
    event("turn.ended", { turn: "u", state: "done" }),
  ].reduce(apply, EMPTY)
  const fold = timeline(state, "Claude").find((line) => line.kind === "fold")!
  expect(holds(fold, "run the tests")).toBe(true)
  const item = state.items.find((one) => one.id === "a")!
  expect(folds(item, "run the tests")).toBe(false)
  expect(folds(item, "pnpm test")).toBe(true)
})

test("Find locates the destination without opening the message, but reveals even a short match inside it", () => {
  const state = [
    event("turn.started", { turn: "u" }),
    event("message.sent", {
      item: "e",
      turn: "u",
      to: { thread: "b", title: "Typography" },
      text: "Check the poster\n\nUse 48 px.",
      state: "answered",
    }),
  ].reduce(apply, EMPTY)
  const item = state.items.find((one) => one.id === "e")!
  const line = { kind: "item", item } as const
  expect(holds(line, "typography")).toBe(true)
  expect(folds(item, "typography")).toBe(false)
  expect(holds(line, "PX")).toBe(true)
  expect(folds(item, "PX")).toBe(true)
  expect(folds(item, "")).toBe(false)
})

test("Find opens a change only for the lines its diff shows", () => {
  const far = Array.from({ length: 40 }, (_, n) => `line ${n}`)
  const state = [
    event("turn.started", { turn: "u" }),
    event("tool.started", {
      item: "a",
      turn: "u",
      title: "Edit keys.ts",
      tool: "edit",
      status: "completed",
      content: [
        {
          kind: "diff",
          path: "src/keys.ts",
          old: [...far, "let was"].join("\n"),
          new: [...far, "const now"].join("\n"),
        },
      ],
    }),
  ].reduce(apply, EMPTY)
  const call = state.items.find((one) => one.id === "a")!
  expect(folds(call, "const now")).toBe(true)
  // Near the change, so shown; far from it, so not.
  expect(folds(call, "line 39")).toBe(true)
  expect(folds(call, "line 20")).toBe(false)
  // The folder and the name are drawn apart.
  expect(folds(call, "keys.ts")).toBe(true)
  expect(folds(call, "src/keys")).toBe(false)
})

test("Find matches a sub-agent row's label, role and report's first line, never its now", () => {
  const play = (...events: Event[]) => events.reduce(apply, EMPTY)
  const state = play(
    event(
      "message.posted",
      { item: "m", turn: "u", text: "hi", images: [] },
      { author: person }
    ),
    event("turn.started", { turn: "u" }),
    event("subagent.started", {
      item: "s",
      subagent: lane("a", {
        title: "Map the keys",
        role: "Explore",
        model: "Haiku 5.5",
      }),
    }),
    event("subagent.started", {
      item: "z",
      subagent: lane("b", { role: "general-purpose", model: "Opus 5.5" }),
    }),
    event("tool.started", {
      item: "c",
      turn: "u",
      sub: "a",
      title: "Read settings.ts",
      tool: "read",
      status: "running",
      content: [],
    })
  )
  const group = timeline(state, "Claude").find(
    (line) => line.kind === "subagents"
  )!
  const lanes = { byId: byId(state.subagents), model: "Opus 5.5" }
  expect(holds(group, "explore", lanes)).toBe(true)
  expect(holds(group, "MAP THE", lanes)).toBe(true)
  expect(holds(group, "general", lanes)).toBe(true)
  // A model the row names, but not its parent's, which it does not.
  expect(holds(group, "haiku", lanes)).toBe(true)
  expect(holds(group, "opus", lanes)).toBe(false)
  expect(holds(group, "opus", { ...lanes, model: "Sonnet 5.5" })).toBe(true)
  // What it does now is not its words, nor are its entries.
  expect(holds(group, "settings", lanes)).toBe(false)
  // Without its record, a row holds nothing.
  expect(holds(group, "explore")).toBe(false)

  // Done, its report's first line is: read again from its new record.
  const done = apply(
    state,
    event("subagent.ended", {
      subagent: "a",
      turn: "u",
      state: "done",
      report: "Read in **3 places**\nsidebar.ts",
      ended: 9,
    })
  )
  const ended = { byId: byId(done.subagents) }
  const settled = timeline(done, "Claude").find(
    (line) => line.kind === "subagents"
  )!
  expect(holds(settled, "in 3 places", ended)).toBe(true)
  expect(holds(settled, "sidebar.ts", ended)).toBe(false)
  // The anchor is the same entry; the record changed.
  expect(settled.kind === "subagents" && settled.items[0]).toBe(
    group.kind === "subagents" && group.items[0]
  )
})

test("Find reads an answered Question's line: what was asked and what was decided (#3439)", () => {
  const state = [
    event(
      "message.posted",
      { item: "m", turn: "u", text: "hi", images: [] },
      { author: person }
    ),
    event("turn.started", { turn: "u" }),
    event("question.asked", {
      item: "q",
      turn: "u",
      title: "Which layout stays?",
      app: "agents.asks",
      choices: [
        { id: "keep", name: "Keep both", allows: true, always: false },
        { id: "drop", name: "Drop the old one", allows: true, always: false },
      ],
    }),
    event("turn.ended", { turn: "u", state: "done" }),
    event(
      "question.answered",
      { item: "q", choice: "drop" },
      { author: person }
    ),
  ].reduce(apply, EMPTY)
  const line = timeline(state, "Claude").find(
    (one) => one.kind === "item" && one.item.id === "q"
  )!
  expect(holds(line, "layout")).toBe(true)
  expect(holds(line, "drop the old")).toBe(true)
  expect(holds(line, "keep both")).toBe(false)
})
