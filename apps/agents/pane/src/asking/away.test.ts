import type { Pointed } from "@banda/contract/agents"
import { expect, test, vi } from "vitest"
import {
  AGAIN,
  answerOf,
  answering,
  due,
  looks,
  refusedAfter,
  rereads,
  shownOf,
} from "./away"

const asked = (state: "open" | "answered") =>
  ({
    title: "Release 2.4",
    harness: "claude",
    machine: "devbox",
    question: {
      id: "q1",
      author: { kind: "agent", id: "a1" },
      at: 1,
      body: { kind: "question", state, title: "Ship it?" },
    },
  }) as unknown as Pointed

test("a Question read there is its card, named by its Task and machine", () => {
  const shown = shownOf({ state: "ready", view: asked("open") })
  expect(shown).toMatchObject({ kind: "card", task: "Release 2.4 on devbox" })
  const here = { ...asked("open"), machine: undefined }
  expect(shownOf({ state: "ready", view: here })).toMatchObject({
    task: "Release 2.4",
  })
})

test("gone is quiet; out of reach, from before or unreached, the line that says where to answer; nothing while it reads", () => {
  const quiet = (code: string) => shownOf({ state: "refused", code })
  expect(quiet("not_found")).toMatchObject({ kind: "quiet" })
  expect(quiet("forbidden").kind).toBe("line")
  expect(quiet("unknown").kind).toBe("line")
  expect(quiet("unreached").kind).toBe("line")
  expect(shownOf({ state: "loading" }).kind).toBe("none")
})

test("the answer names the very Question read, in its Project", () => {
  expect(answerOf("p2", asked("open"), "accept")).toEqual({
    project: "p2",
    item: "q1",
    choice: "accept",
  })
  const filled = answerOf("p2", asked("open"), "accept", { answer: "1" })
  expect(filled.values).toEqual({ answer: "1" })
})

test("a card answered here waits until a read says it is answered, as one answered elsewhere already", () => {
  expect(answering(false, asked("open"))).toBe(false)
  expect(answering(true, asked("open"))).toBe(true)
  // The answer was refused, as the Question had its answer: read again,
  // it is drawn answered, waiting for nothing.
  expect(answering(true, asked("answered"))).toBe(false)
  expect(shownOf({ state: "ready", view: asked("answered") }).kind).toBe("card")
})

test("it is due to read again only while it waits open, in sight, with no answer on the way", () => {
  const open = { state: "ready", view: asked("open") } as const
  expect(due(open, true, false)).toBe(true)
  expect(due(open, false, false)).toBe(false)
  expect(due(open, true, true)).toBe(false)
  expect(due({ state: "ready", view: asked("answered") }, true, false)).toBe(
    false
  )
  expect(due({ state: "refused", code: "not_found" }, true, false)).toBe(false)
  expect(due({ state: "refused", code: "unreached" }, true, false)).toBe(false)
  expect(due({ state: "loading" }, true, false)).toBe(false)
})

test("the clock reads every AGAIN while due, and stops as it is answered, gone or out of sight", () => {
  vi.useFakeTimers()
  try {
    const read = vi.fn()
    const clock = rereads(read)
    const open = { state: "ready", view: asked("open") } as const
    clock(due(open, true, false))
    clock(due(open, true, false))
    vi.advanceTimersByTime(AGAIN * 2)
    expect(read).toHaveBeenCalledTimes(2)
    const stops = [
      due({ state: "ready", view: asked("answered") }, true, false),
      due({ state: "refused", code: "not_found" }, true, false),
      due(open, false, false),
    ]
    for (const stop of stops) {
      read.mockClear()
      clock(due(open, true, false))
      vi.advanceTimersByTime(AGAIN)
      expect(read).toHaveBeenCalledTimes(1)
      clock(stop)
      vi.advanceTimersByTime(AGAIN * 3)
      expect(read).toHaveBeenCalledTimes(1)
    }
    expect(vi.getTimerCount()).toBe(0)
  } finally {
    vi.useRealTimers()
  }
})

test("a read that does not reach that machine keeps the card as last read; one refused there does not", () => {
  const open = { state: "ready", view: asked("open") } as const
  expect(refusedAfter(open, "unreached", true)).toBe(open)
  expect(refusedAfter(open, "unreached", false)).toEqual({
    state: "refused",
    code: "unreached",
  })
  expect(refusedAfter(open, "not_found", false)).toEqual({
    state: "refused",
    code: "not_found",
  })
  const gone = { state: "refused", code: "not_found" } as const
  expect(refusedAfter(gone, "unreached", true)).toBe(gone)
  expect(refusedAfter({ state: "loading" }, "unreached", true)).toEqual({
    state: "refused",
    code: "unreached",
  })
})

test("it reads again in sight or to the front while it waits, or while out of reach; never answered or gone", () => {
  const open = { state: "ready", view: asked("open") } as const
  expect(looks(open, true)).toBe(true)
  expect(looks(open, false)).toBe(false)
  expect(looks({ state: "ready", view: asked("answered") }, true)).toBe(false)
  expect(looks({ state: "refused", code: "not_found" }, true)).toBe(false)
  expect(looks({ state: "refused", code: "unreached" }, false)).toBe(true)
  expect(looks({ state: "refused", code: "forbidden" }, true)).toBe(false)
  expect(looks({ state: "loading" }, true)).toBe(false)
})
