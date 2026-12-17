import type { Pointed } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { answerOf, answering, shownOf } from "./pointed"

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
