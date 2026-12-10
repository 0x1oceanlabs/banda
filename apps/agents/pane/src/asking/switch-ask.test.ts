import { describe, expect, it } from "vitest"
import type { Field } from "@banda/contract/agents"
import type { HarnessView, Limits } from "@banda/contract/harnesses"
import {
  accountLine,
  accountsOf,
  moveWords,
  rowsOf,
  tasksField,
} from "./switch-ask"

const DAY = 24 * 60 * 60 * 1000
const NOW = 1_000 * DAY

const form: Field[] = [
  {
    id: "tasks",
    title: "Tasks",
    required: true,
    secret: false,
    input: {
      kind: "choices",
      choices: [
        { value: "t1", name: "Overview zoom", description: "c1" },
        { value: "t2", name: "Audit the sidebar", description: "c1" },
      ],
      default: ["t1", "t2"],
      fewest: 1,
    },
  },
]

const limits = (harness: string, ...used: number[]): Limits =>
  ({
    harness,
    name: harness.toUpperCase(),
    windows: used.map((share, at) => ({
      id: `w${at}`,
      kind: "weekly",
      label: at === 0 ? "Weekly" : "Weekly · Fable",
      used: share,
      resets_at: NOW + (at + 1) * DAY,
      lasts: 7 * DAY,
    })),
  }) as unknown as Limits

describe("the Question that asks to move Tasks", () => {
  it("has a row for each Task of its form, with the account it is on", () => {
    expect(rowsOf(tasksField(form))).toEqual([
      { task: "t1", title: "Overview zoom", from: "c1" },
      { task: "t2", title: "Audit the sidebar", from: "c1" },
    ])
    expect(tasksField(form)?.id).toBe("tasks")
    expect(rowsOf(tasksField(undefined))).toEqual([])
  })

  it("shows the accounts they are on, each once, then the one they go to", () => {
    expect(accountsOf(rowsOf(tasksField(form)), "c2")).toEqual(["c1", "c2"])
  })

  it("says an account's fullest window, and warns from the share set", () => {
    const harnesses = [{ id: "c1", name: "C1" }] as HarnessView[]
    const line = accountLine("c1", harnesses, [limits("c1", 40, 92)], NOW, 80)
    expect(line).toEqual({
      id: "c1",
      name: "C1",
      used: 92,
      words: "Weekly · Fable 92% spent · starts again in 2d",
      warns: true,
    })
    const quiet = accountLine("c2", harnesses, [limits("c2", 17)], NOW, 80)
    expect(quiet).toMatchObject({ name: "C2", used: 17, warns: false })
    expect(accountLine("c3", harnesses, [], NOW, 80)).toEqual({
      id: "c3",
      name: "c3",
      warns: false,
    })
  })

  it("says when an account is out, and finds one read under another ID", () => {
    const out = { ...limits("c1", 100), also: ["c9"] } as Limits
    const line = accountLine("c9", [], [out], NOW, 80)
    expect(line.words).toMatch(/^Weekly 100% spent · out until /)
  })

  it("counts what is ticked in its answer", () => {
    expect(moveWords(2, "C2")).toBe("Move 2 Tasks to C2")
    expect(moveWords(1, "C2")).toBe("Move 1 Task to C2")
  })
})
