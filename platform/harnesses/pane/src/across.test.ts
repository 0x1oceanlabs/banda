import type { Engine } from "@banda/contract"
import type { UsageNow, UsageRow } from "@banda/contract/harnesses"
import { DAY } from "@banda/ui/lib/words"
import { expect, test, vi } from "vitest"
import { type Machine, combine, commonUntil, idOn, lastDay } from "./across"
import {
  accountsOf,
  breakdown,
  counterFor,
  distinct,
  lastDayWords,
  totalOf,
} from "./usage"

const machine = (name: string, call = vi.fn()): Machine => ({
  key: name,
  name,
  engine: { call } as unknown as Engine,
  away: false,
})

function request(session: string, input = 100, record?: string): UsageRow {
  return {
    session,
    record,
    day: 10 * DAY,
    harness: "work",
    model: "model",
    total: {
      sessions: 1,
      prompts: 0,
      requests: 1,
      cost_usd: input / 100,
      unpriced: 0,
      tokens: { input, output: 0, cache_read: 0, cache_write: 0 },
    },
  }
}

function report(...rows: UsageRow[]): UsageNow {
  return {
    at: 1,
    reading: true,
    counting: false,
    since: 10 * DAY,
    until: 11 * DAY,
    price_revision: "one",
    reads: [{ harness: "work", name: "Work", read_at: 1, problems: [] }],
    total: {
      ...totalOf(rows),
      sessions: new Set(rows.map((r) => r.session)).size,
    },
    rows,
  }
}

test("only common sessions need detail, both continuations count and a filter can leave either copy", async () => {
  const header = (extra: number) => ({
    ...request("common"),
    total: {
      sessions: 1,
      ...totalOf([request("common"), request("common", extra)]),
    },
  })
  const left = vi
    .fn()
    .mockResolvedValue(
      report(request("common", 100, "shared"), request("common", 100, "a"))
    )
  const right = vi
    .fn()
    .mockResolvedValue(
      report(request("common", 100, "shared"), request("common", 120, "b"))
    )
  const here = machine("here", left)
  const there = machine("there", right)
  const joined = await combine(
    [
      { machine: here, usage: report(header(100), request("mine")) },
      { machine: there, usage: report(header(120)) },
    ],
    []
  )
  expect(joined.missing).toEqual([])
  for (const read of [left, right]) {
    expect(read).toHaveBeenCalledExactlyOnceWith("harnesses.usage", {
      since: 10 * DAY,
      until: 11 * DAY,
      split_sessions: ["common"],
    })
  }
  const combined = joined.usage!
  expect(combined.total).toMatchObject({
    sessions: 2,
    requests: 4,
    cost_usd: 4.2,
  })
  const accounts = accountsOf(
    undefined,
    combined.reads.map((r) => r.harness)
  )
  expect(accounts.map((a) => a.id)).toEqual([
    idOn(here, "work"),
    idOn(there, "work"),
  ])
  expect(breakdown(combined, accounts, "tokens")).toMatchObject({
    amount: "420",
    repeated: 1,
  })
  expect(breakdown(combined, accounts.slice(1), "cost")).toMatchObject({
    amount: "$2.20",
    repeated: 0,
  })
  expect(lastDayWords(combined)).toBe("Last 24h · 420 tokens · $4.20")
})

test("a longer streaming record wins, then a priced copy; two IDs with the same counts both stand", () => {
  const short = request("s", 90, "x")
  const priced = request("s", 100, "x")
  const other = request("s", 100, "y")
  const unknown = {
    ...priced,
    total: { ...priced.total, cost_usd: 0, unpriced: 1 },
  }
  expect(distinct([short, unknown, other])).toEqual([unknown, other])
  expect(distinct([unknown, priced, short, other])).toEqual([priced, other])
})

test("disjoint sessions use no extra read and different price tables suppress only the cost comparison", async () => {
  const call = vi.fn()
  const sources = ["here", "there"].map((name) => ({
    machine: machine(name, call),
    usage: {
      ...report(request(name)),
      price_revision: name,
      before: { ...report(request(name, 50)), price_revision: name },
    },
  }))
  const { usage } = await combine(sources, [])
  const accounts = accountsOf(
    undefined,
    usage!.reads.map((r) => r.harness)
  )
  expect(call).not.toHaveBeenCalled()
  expect(usage!.mixedPrices).toBe(true)
  expect(breakdown(usage!, accounts, "cost").delta).toBeUndefined()
  expect(breakdown(usage!, accounts, "tokens").delta).toBe(1)
  const partial = await combine(sources, ["away"])
  expect(partial.usage?.before).toBeUndefined()
  expect(lastDayWords(partial.usage)).toContain("Partial")
})

test("a changed journal, an old engine and disabled reading leave a named gap, never a double charge", async () => {
  const index = report(request("s"))
  const read = (input: number) =>
    vi.fn().mockResolvedValue(report(request("s", input, "r")))
  const result = await combine(
    [
      { machine: machine("here", read(100)), usage: index },
      { machine: machine("changed", read(101)), usage: index },
      {
        machine: machine("old"),
        usage: report({ ...request("s"), session: undefined }),
      },
      { machine: machine("off"), usage: { ...index, reading: false } },
    ],
    []
  )
  expect(result.missing).toEqual([
    "changed · Journals changed during the read",
    "old · Update Banda to combine journals",
    "off · Usage reading is off",
  ])
  expect(result.usage?.total.requests).toBe(1)
  expect(result.usage?.reads).toHaveLength(1)
  expect(lastDayWords(result.usage)).toBe(
    "Last 24h · 100 tokens · $1.00 · Partial"
  )
})

test.each([
  { harness: "reassigned" },
  { day: 9 * DAY },
  { model: "another" },
  { total: { ...request("s").total, cost_usd: 3 } },
])(
  "a detail row that changed its group or cost is refused (%j)",
  async (change) => {
    const call = vi
      .fn()
      .mockResolvedValue(report({ ...request("s", 100, "shared"), ...change }))
    const good = vi.fn().mockResolvedValue(report(request("s", 100, "shared")))
    const result = await combine(
      [
        { machine: machine("here", good), usage: report(request("s")) },
        { machine: machine("arc", call), usage: report(request("s")) },
      ],
      []
    )
    expect(result.missing).toEqual(["arc · Journals changed during the read"])
    expect(result.usage?.total.cost_usd).toBe(1)
  }
)

test("one common end for a slow clock ignores a host that is away", () => {
  const arc = machine("arc")
  Object.assign(arc.engine, { offset: -2000.5, roundTrip: 41 })
  expect(commonUntil([machine("here"), arc], 10_000)).toBe(7979)
  expect(commonUntil([machine("here"), { ...arc, away: true }], 10_000)).toBe(
    10_000
  )
})

test("the bar uses a common rolling interval, skips the offline engine and marks missing reads", async () => {
  const local = vi.fn().mockResolvedValue(report(request("mine")))
  const other = vi.fn()
  const away = {
    name: "arc",
    named: { name: "arc", icon: "server" },
    engine: machine("arc", other).engine,
    away: true,
  }
  const day = await lastDay(machine("here", local).engine, [away], 11 * DAY)
  expect(local).toHaveBeenCalledWith("harnesses.usage", {
    since: 10 * DAY,
    until: 11 * DAY,
    split_sessions: [],
  })
  expect(other).not.toHaveBeenCalled()
  expect(lastDayWords(day)).toContain("Partial")
  other.mockResolvedValue(report(request("arc", 200)))
  const remote = await lastDay(
    machine("here", local).engine,
    [{ ...away, away: false }],
    11 * DAY,
    true
  )
  expect(local).toHaveBeenCalledTimes(1)
  expect(lastDayWords(remote)).toBe("Last 24h · 200 tokens · $2.00 · Partial")
})

test("both intervals ask for sessions; missing history leaves the current interval available", async () => {
  const current = report(request("s"))
  const call = vi
    .fn()
    .mockResolvedValueOnce(current)
    .mockRejectedValueOnce(new Error())
  const answer = await counterFor(call, true)("24h", 11 * DAY)
  expect(answer.total).toEqual(current.total)
  expect(answer.before).toBeUndefined()
  expect(call.mock.calls).toEqual([
    [{ since: 10 * DAY, until: 11 * DAY, read: true, split_sessions: [] }],
    [{ since: 9 * DAY, until: 10 * DAY, split_sessions: [] }],
  ])
})
