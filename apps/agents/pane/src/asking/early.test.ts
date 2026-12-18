import type { PointerWaits } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { pointedOf } from "./early"

const row = (machine?: string) =>
  ({
    entry: "e1",
    project: "p1",
    pointed: {
      title: "Release 2.4",
      harness: "claude",
      ...(machine && { machine }),
      question: {
        id: "q1",
        author: { kind: "agent", id: "a1" },
        at: 7,
        body: { kind: "question", state: "open", title: "Ship it?" },
      },
    },
  }) as unknown as PointerWaits

test("one the engine names is counted as its card says it: its Question by its Project, its Task's name and machine, its words", () => {
  expect(pointedOf(row())).toEqual({
    id: "e1",
    question: "p1/q1",
    who: "Release 2.4",
    words: "Ship it?",
    at: 7,
  })
  expect(pointedOf(row("devbox")).who).toBe("Release 2.4 on devbox")
})
