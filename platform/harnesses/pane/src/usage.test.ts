import type { Engine } from "@banda/contract"
import { limitsAcross } from "./readings"
import type {
  AccountList,
  HarnessView,
  UsageRow,
  UsageNow,
  UsageTotal,
} from "@banda/contract/harnesses"
import { DAY } from "@banda/ui/lib/words"
import { expect, test } from "vitest"
import { limitGroups, paceOf } from "./limits"
import {
  COST,
  comparison,
  counterFor,
  selected,
  unit,
  unpriced,
  TOKENS,
  accountsOf,
  byAccount,
  breakdown,
  byModel,
  daysOf,
  changeWords,
  deltaOf,
  dollars,
  count,
  hitRate,
  rowsOn,
  spanOf,
  totalOf,
} from "./usage"

const view = (id: string, name: string, harness = id): HarnessView => ({
  id,
  name,
  short: name,
  enabled: true,
  command: [],
  env: [],
  harness,
  kind: "subscription",
  mark: name.slice(0, 1),
  colour: 1,
  sessions: id,
  signs_in: false,
})

/** The list as its machine says it, with its Harnesses' titles. */
const answer = (accounts: HarnessView[]): AccountList => ({
  at: 0,
  accounts,
  harnesses: [
    ["claude", "Claude Code"],
    ["codex", "Codex"],
  ].map(([id, title]) => ({
    id: id!,
    title: title!,
    next: { id: `${id}-2`, name: "", colour: 1 },
    models: [],
  })),
})

const views = [
  view("claude", "Claude Code"),
  view("work", "Work", "claude"),
  view("codex", "Codex"),
]
const list = answer(views)

const total = (cost: number, input: number, cache_read = 0): UsageTotal => ({
  tokens: { input, cache_read, cache_write: 0, output: 10 },
  sessions: 1,
  prompts: 2,
  requests: 3,
  cost_usd: cost,
  unpriced: 0,
})

const row = (
  day: number,
  harness: string,
  model: string,
  t: UsageTotal
): UsageRow => ({
  day: day * DAY,
  harness,
  model,
  total: t,
})

const rows = [
  row(10, "claude", "opus", total(2, 100, 300)),
  row(10, "work", "opus", total(1, 50)),
  row(12, "codex", "gpt-5", total(0.5, 40, 60)),
]

test("each account keeps its emblem's colour, whatever else is shown", () => {
  const accounts = accountsOf(
    answer(views.map((one, at) => ({ ...one, colour: at === 0 ? 0 : at + 1 }))),
    ["codex", "claude", "gone"]
  )
  expect(accounts.map((a) => [a.id, a.harness, a.key])).toEqual([
    ["claude", "Claude Code", "a0"],
    ["codex", "Codex", "a2"],
    ["gone", undefined, "a3"],
  ])
  // Work is not shown, and Codex keeps its own colour all the same.
  expect(accounts.map((a) => a.colour)).toEqual([
    "var(--account-own)",
    "var(--account-3)",
    "var(--account-own)",
  ])
})

test("two accounts of the same name on one machine keep their local IDs in filters and charts", () => {
  const accounts = accountsOf(
    answer([view("one", "Work", "codex"), view("two", "Work", "codex")]),
    ["one", "two"]
  )
  expect(accounts.map((a) => a.name)).toEqual(["Work · one", "Work · two"])
})

test("the days are each account's values, an empty day too", () => {
  const accounts = accountsOf(list, ["claude", "work", "codex"])
  const days = daysOf(rows, accounts, COST, 10 * DAY + 5, 13 * DAY)
  expect(days).toEqual([
    { day: 10 * DAY, a0: 2, a1: 1, a2: 0 },
    { day: 11 * DAY, a0: 0, a1: 0, a2: 0 },
    { day: 12 * DAY, a0: 0, a1: 0, a2: 0.5 },
  ])
})

test("turning an account off leaves it out of the sums", () => {
  const on = rowsOn(rows, new Set(["claude", "codex"]))
  const sum = totalOf(on)
  expect(sum.cost_usd).toBe(2.5)
  expect(TOKENS(sum)).toBe(100 + 300 + 10 + 40 + 60 + 10)
  expect(sum.prompts).toBe(4)
})

test("by account has shares, by model the accounts that used it", () => {
  const accounts = accountsOf(list, ["claude", "work", "codex"])
  const by = byAccount(rows, accounts, COST)
  expect(by.map((b) => [b.account.id, b.value, b.share])).toEqual([
    ["claude", 2, 2 / 3.5],
    ["work", 1, 1 / 3.5],
    ["codex", 0.5, 0.5 / 3.5],
  ])
  const models = byModel(rows, accounts, COST)
  expect(models.map((m) => [m.model, m.value, m.requests])).toEqual([
    ["opus", 3, 6],
    ["gpt-5", 0.5, 3],
  ])
  expect(models[0]!.accounts.map((a) => a.id)).toEqual(["claude", "work"])
})

test("the cache's hit rate is what was read from it of all read", () => {
  expect(hitRate(total(0, 100, 300).tokens)).toBe(0.75)
  expect(hitRate(total(0, 0, 0).tokens)).toBeUndefined()
})

test("a period asks for whole UTC days, and the one before it while kept", () => {
  const now = 100 * DAY + 6 * 3_600_000
  const week = spanOf("7d", now)
  expect(week.since).toBe(94 * DAY)
  expect(week.before).toEqual({
    since: 94 * DAY - (now - 94 * DAY),
    until: 94 * DAY,
  })
  expect(spanOf("24h", now).since).toBe(now - DAY)
  expect(spanOf("90d", now).before).toBeUndefined()
  expect(deltaOf(118, 100)).toBeCloseTo(0.18)
  expect(deltaOf(5, 0)).toBeUndefined()
})

test("a change past double reads as times as much", () => {
  expect(changeWords(0.18)).toBe("+18%")
  expect(changeWords(-0.4)).toBe("−40%")
  expect(changeWords(1)).toBe("×2")
  expect(changeWords(1.44)).toBe("×2.4")
  expect(changeWords(116.97)).toBe("×118")
})

test("values are written short", () => {
  expect(dollars(9.2)).toBe("$9.20")
  expect(dollars(214.4)).toBe("$214")
  expect(dollars(1520)).toBe("$1.52k")
  expect(count(3_040_000)).toBe("3.0M")
  expect(count(12_400)).toBe("12k")
})

test("the pace word compares the share with even spending", () => {
  const now = 10 * DAY
  const week = {
    id: "w",
    kind: "weekly",
    label: "Weekly",
    lasts: 7 * DAY,
    resets_at: now + 3.5 * DAY,
  } as const
  expect(paceOf({ ...week, used: 80 }, now)?.words).toBe("Ahead of pace")
  expect(paceOf({ ...week, used: 52 }, now)?.words).toBe("On pace")
  expect(paceOf({ ...week, used: 20 }, now)?.words).toBe("Under pace")
  expect(paceOf({ ...week, used: 100 }, now)?.words).toBe("Out")
  expect(paceOf({ ...week, used: 20, lasts: undefined }, now)).toBeUndefined()
})

test("Limits keeps unread entries, hides disabled ones and folds shared logins", () => {
  const list = answer([
    ...views,
    view("c3", "C3", "claude"),
    view("alias", "Personal", "claude"),
    view("grok", "Grok Build"),
    { ...view("disabled", "Off"), enabled: false },
  ])
  const window = {
    id: "week",
    kind: "weekly",
    label: "Weekly",
    used: 100,
  } as const
  const limits = [
    {
      harness: "claude",
      name: "Claude Code",
      windows: [],
      failed: { at: 1, why: "Offline" },
    },
    {
      harness: "work",
      name: "Work",
      plan: "Max",
      also: ["alias"],
      windows: [window],
    },
    { harness: "c3", name: "C3", plan: "Max", windows: [window] },
  ]
  const groups = limitGroups(list, limits, 10)
  expect(groups.map((g) => g.title)).toEqual([
    "Claude Code",
    "Codex",
    "Grok Build",
  ])
  expect(groups[0]).toMatchObject({ plan: "Max", window: "Weekly", out: 2 })
  expect(groups[0]?.accounts.map((a) => a.name)).toEqual([
    "Claude Code",
    "Work",
    "C3",
  ])
  expect(groups[0]?.accounts[1]?.aliases).toEqual(["Personal"])
  expect(groups[2]?.accounts[0]?.missing).toBe("Limits unavailable")
})

test("combined limits keep local IDs and warning thresholds separate and hide a shared login's aliases", () => {
  const seen = (name: string, local: boolean) => ({
    machine: { key: name, name, away: false, engine: {} as Engine },
    reading: {
      list: answer(local ? [views[0]!] : views),
      limits: {
        state: "ready" as const,
        view: {
          at: 0,
          look: "icon" as const,
          warn: local ? 80 : 60,
          limits: [
            {
              harness: "claude",
              name: "Claude Code",
              kind: "claude",
              email: "same@example.com",
              windows: [],
              also: local ? [] : ["work"],
            },
            ...(local
              ? []
              : [
                  {
                    harness: "codex",
                    name: "Codex",
                    kind: "codex",
                    email: "same@example.com",
                    windows: [],
                  },
                ]),
          ],
        },
      },
      journal: { state: "loading" } as const,
      period: undefined,
    },
  })
  const joined = limitsAcross([
    seen("here", true),
    seen("arc", false),
    {
      machine: {
        key: "away",
        name: "Laptop",
        away: true,
        engine: {} as Engine,
      },
    },
  ])
  expect(joined.missing).toEqual(["Laptop is away"])
  if (joined.live.state !== "ready") throw new Error("Missing limits")
  const groups = limitGroups(joined.list, joined.live.view.limits, 0)
  expect(
    groups.flatMap((g) =>
      g.accounts.map((a) => [
        a.name,
        joined.origins.get(a.id),
        joined.warnings.get(a.id),
      ])
    )
  ).toEqual([
    ["Claude Code", ["here", "arc"], 80],
    ["Codex", ["arc"], 60],
  ])
})

test("removing the only selected account still leaves sources to count", () => {
  const off = new Set(["codex", "work"])
  expect([
    ...selected(accountsOf(list, ["codex", "claude", "work"]), off),
  ]).toEqual(["claude"])
  expect([...selected(accountsOf(list, ["codex", "work"]), off)]).toEqual([
    "work",
    "codex",
  ])
})

const counted: UsageNow = {
  at: 1,
  reading: true,
  since: 9 * DAY,
  until: 11 * DAY,
  price_revision: "test",
  reads: [{ harness: "claude", name: "Claude Code", read_at: 1, problems: [] }],
  total: rows[0]!.total,
  rows: [rows[0]!],
}

test("periods picked during the first scan wait to compare the indexed history", async () => {
  const calls: boolean[] = []
  let finish!: (value: UsageNow) => void
  const scan = new Promise<UsageNow>((resolve) => {
    finish = resolve
  })
  const read = counterFor(({ read }) => {
    calls.push(!!read)
    return read ? scan : Promise.resolve(counted)
  })
  const week = read("7d")
  const day = read("24h")
  expect(calls).toEqual([true])
  finish(counted)
  expect((await week).before).toEqual(counted)
  expect((await day).before).toEqual(counted)
  expect(calls).toEqual([true, false, false, false])
  expect((await read("90d")).before).toBeUndefined()
  expect(calls.filter(Boolean)).toHaveLength(1)
})

test("the summary names a single prompt, request or token", () => {
  expect(unit(1, "prompt")).toBe("prompt")
  expect(unit(0, "prompt")).toBe("prompts")
  expect(unit(1, "request")).toBe("request")
  expect(unit(2, "request")).toBe("requests")
  expect(unit(1, "token")).toBe("token")
})

test("a failed scan can be tried again", async () => {
  const calls: boolean[] = []
  const read = counterFor(async ({ read }) => {
    calls.push(!!read)
    if (calls.length === 1) throw Error("offline")
    return counted
  })
  await expect(read("7d")).rejects.toThrow("offline")
  await read("7d")
  expect(calls).toEqual([true, true, false])
})

test("no invented session counts or models for prompt-only rows", () => {
  const prompt = { ...total(0, 0), requests: 0 }
  const some = [row(10, "claude", "unknown", prompt), ...rows]
  expect(totalOf(some)).not.toHaveProperty("sessions")
  expect(
    byModel(some, accountsOf(list, ["claude"]), TOKENS).map((m) => m.model)
  ).toEqual(["opus", "gpt-5"])
})

test("missing prices affect the estimate but not token comparisons", () => {
  const on = new Set(["claude"])
  const missing = {
    ...counted.total,
    cost_usd: 0,
    unpriced: counted.total.requests,
  }
  const a = { ...counted, before: counted }
  expect(comparison(a, on, counted.total, COST)).toBe(0)
  expect(comparison(a, on, missing, COST)).toBeUndefined()
  expect(comparison(a, on, missing, TOKENS)).toBe(0)
  expect(
    comparison(
      {
        ...a,
        before: {
          ...counted,
          rows: [row(10, "claude", "opus", { ...missing, unpriced: 1 })],
        },
      },
      on,
      counted.total,
      COST
    )
  ).toBeUndefined()
  expect(unpriced(missing)).toBe(true)
  expect(unpriced({ ...missing, unpriced: 1 })).toBe(false)
  expect(dollars(0.000774)).toBe("<$0.01")
})

test("an incomplete or absent journal suppresses comparisons for that selection", () => {
  const on = new Set(["claude"])
  const partial = {
    ...counted,
    reads: [{ ...counted.reads[0]!, problems: ["Some data remains."] }],
  }
  expect(
    comparison({ ...counted, before: partial }, on, counted.total, TOKENS)
  ).toBeUndefined()
  expect(
    comparison({ ...partial, before: counted }, on, counted.total, TOKENS)
  ).toBeUndefined()
  expect(
    comparison(
      { ...counted, before: { ...counted, reads: [] } },
      on,
      counted.total,
      TOKENS
    )
  ).toBeUndefined()
})

test("only counted values go into a cost chart and both tables explain the omissions", () => {
  const account = accountsOf(list, ["claude", "work", "codex"])
  const missing = { ...total(0, 100), unpriced: 3 }
  const usage = {
    ...counted,
    reads: [
      ...counted.reads,
      { harness: "work", name: "Work", read_at: null, problems: [] },
      { harness: "codex", name: "Codex", read_at: 1, problems: [] },
    ],
    rows: [...counted.rows, row(10, "codex", "new", missing)],
  }
  const cost = breakdown(usage, account, "cost")
  expect(cost.amount).toBe("$2.00")
  expect(cost.amounts.map((a) => a.amount)).toEqual(["$2.00", "—", "Unpriced"])
  expect(cost.models.map((m) => m.amount)).toEqual(["$2.00", "Unpriced"])
  expect(cost.chartAccounts.map((a) => a.id)).toEqual(["claude"])
  expect(cost.issues.map((r) => r.harness)).toEqual(["work"])
  expect(cost.shares).toBe(false)
  const codexOnly = account.filter((a) => a.id === "codex")
  expect(breakdown(usage, codexOnly, "cost")).toMatchObject({
    amount: "Unpriced",
    chartAccounts: [],
    issues: [],
    shares: false,
  })
  expect(breakdown(usage, codexOnly, "tokens")).toMatchObject({
    amount: "110",
    partial: false,
    shares: true,
  })
})

test("a successful empty read remains a zero while an incomplete one does not", () => {
  const account = accountsOf(list, ["claude", "work"])
  const read = { harness: "work", name: "Work", read_at: 1, problems: [] }
  const view = (problems: string[]) =>
    breakdown(
      { ...counted, reads: [...counted.reads, { ...read, problems }] },
      account,
      "tokens"
    )
  expect(view([]).amounts[1]?.amount).toBe("0")
  expect(view(["Offline"]).amounts[1]?.amount).toBe("—")
})

test("a day with only unpriced requests is a gap, unlike a quiet day or an explicit zero", () => {
  const account = accountsOf(list, ["claude"])
  const missing = { ...total(0, 100), unpriced: 3 }
  const some = [
    row(10, "claude", "priced", total(2, 100)),
    row(11, "claude", "new", missing),
    row(11, "claude", "unknown", { ...total(0, 0), requests: 0 }),
    row(12, "claude", "new", missing),
    row(12, "claude", "free", total(0, 100)),
  ]
  for (const rows of [some, [...some].reverse()]) {
    const days = daysOf(rows, account, COST, 10 * DAY, 14 * DAY)
    expect(days.map((day) => day.a0)).toEqual([2, null, 0, 0])
    expect(daysOf(rows, account, TOKENS, 10 * DAY, 14 * DAY)[1]?.a0).toBe(110)
  }
})
