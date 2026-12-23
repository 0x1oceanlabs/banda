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
  unit,
  unpriced,
  TOKENS,
  accountsOf,
  daysOf,
  changeWords,
  deltaOf,
  dollars,
  count,
  hitRate,
  spanOf,
  colourOf,
  folded,
  pageOf,
  whereOf,
  type Counted,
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

test("an entry keeps its Harness, and one the list no longer has its ID", () => {
  expect(
    accountsOf(list, ["codex", "claude", "gone"]).map((a) => [a.id, a.kind])
  ).toEqual([
    ["claude", "claude"],
    ["codex", "codex"],
    ["gone", undefined],
  ])
  expect(["claude", "codex", "gone"].map(colourOf)).toEqual([
    "var(--account-claude)",
    "var(--chart-1)",
    "var(--muted-foreground)",
  ])
})

test("two accounts of the same name on one machine are told apart by their IDs", () => {
  const accounts = accountsOf(
    answer([view("one", "Work", "codex"), view("two", "Work", "codex")]),
    ["one", "two"]
  )
  expect(accounts.map((a) => a.name)).toEqual(["Work · one", "Work · two"])
})

const series = [
  { id: "claude", key: "a0", name: "Claude Code", colour: "" },
  { id: "codex", key: "a1", name: "Codex", colour: "" },
]

test("the days are each Harness's values, an empty day too", () => {
  expect(daysOf(rows, series, COST, 10 * DAY + 5, 13 * DAY)).toEqual([
    { day: 10 * DAY, a0: 2, a1: 0 },
    { day: 11 * DAY, a0: 0, a1: 0 },
    { day: 12 * DAY, a0: 0, a1: 0.5 },
  ])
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
  expect(dollars(1520)).toBe("$1,520")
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
  expect(groups[0]).toMatchObject({ plan: "Max", window: "Weekly" })
  expect(groups[0]?.accounts.map((a) => a.name)).toEqual([
    "Claude Code",
    "Work",
    "C3",
  ])
  expect(groups[0]?.accounts[1]?.aliases).toEqual(["Personal"])
  expect(groups[2]?.accounts[0]?.missing).toBe("Limits unavailable")
  // With no list a login's other entries go by their IDs.
  const bare = limitGroups(undefined, limits, 10, (id) => id.toUpperCase())
  expect(
    bare.flatMap((g) => g.accounts).find((a) => a.id === "work")?.aliases
  ).toEqual(["ALIAS"])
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

const counted: UsageNow = {
  at: 1,
  reading: true,
  counting: false,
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
  const page = pageOf({ ...counted, rows: some }, [], [], new Map(), "tokens")
  const models = whereOf(page.rows, "model", page.measure, () => "")
  expect(models.map((m) => m.name)).toEqual(["opus", "gpt-5"])
})

test("missing prices affect the estimate but not token comparisons", () => {
  const missing = {
    ...counted.total,
    cost_usd: 0,
    unpriced: counted.total.requests,
  }
  const a = { ...counted, before: counted }
  expect(comparison(a, counted.total, COST)).toBe(0)
  expect(comparison(a, missing, COST)).toBeUndefined()
  expect(comparison(a, missing, TOKENS)).toBe(0)
  expect(
    comparison(
      {
        ...a,
        before: {
          ...counted,
          rows: [row(10, "claude", "opus", { ...missing, unpriced: 1 })],
        },
      },
      counted.total,
      COST
    )
  ).toBeUndefined()
  expect(unpriced(missing)).toBe(true)
  expect(unpriced({ ...missing, unpriced: 1 })).toBe(false)
  expect(dollars(0.000774)).toBe("<$0.01")
})

test("an incomplete or absent journal suppresses comparisons for that selection", () => {
  const partial = {
    ...counted,
    reads: [{ ...counted.reads[0]!, problems: ["Some data remains."] }],
  }
  expect(
    comparison({ ...counted, before: partial }, counted.total, TOKENS)
  ).toBeUndefined()
  expect(
    comparison({ ...partial, before: counted }, counted.total, TOKENS)
  ).toBeUndefined()
  expect(
    comparison(
      { ...counted, before: { ...counted, reads: [] } },
      counted.total,
      TOKENS
    )
  ).toBeUndefined()
})

/** The page of `usage` with the accounts of `list`. */
const pageFor = (
  usage: Counted,
  kind: "cost" | "tokens" = "cost",
  same = new Map<string, string[]>()
) => {
  const named = [...usage.reads, ...usage.rows].map((r) => r.harness)
  const groups = limitGroups(list, [], 0)
  return pageOf(usage, groups, accountsOf(list, named), same, kind)
}

const readOf = (harness: string, read_at: number | null = 1) => ({
  harness,
  name: harness,
  read_at,
  problems: [],
})

test("each account has what it spent, each Harness the sum, and what no one read is not a zero", () => {
  const missing = { ...total(0, 100), unpriced: 3 }
  const usage = {
    ...counted,
    reads: [...counted.reads, readOf("work", null), readOf("codex")],
    rows: [...counted.rows, row(10, "codex", "new", missing)],
  }
  const cost = pageFor(usage)
  const amounts = (page: typeof cost) =>
    page.sections.map((s) => [
      s.title,
      s.amount,
      ...s.lines.map((l) => l.amount),
    ])
  expect(cost.amount).toBe("$2.00")
  expect(amounts(cost)).toEqual([
    ["Claude Code", "$2.00", "$2.00", "—"],
    ["Codex", "Unpriced", "Unpriced"],
  ])
  expect(cost.series.map((s) => s.id)).toEqual(["claude"])
  expect(cost.partial).toBe(true)
  expect(cost.issues.map((r) => r.harness)).toEqual(["work"])
  expect(amounts(pageFor(usage, "tokens"))[1]).toEqual(["Codex", "110", "110"])
  // Claude Code's prompts come apart from its requests.
  const prompts = { ...total(0, 0), requests: 0, prompts: 40 }
  const asked = pageFor({
    ...counted,
    rows: [...counted.rows, row(10, "claude", "unknown", prompts)],
  })
  expect(asked.sections[0]!.lines[0]!.total.prompts).toBe(
    counted.total.prompts + 40
  )
  // Read and empty is a zero; without journals nothing counts it.
  const quiet = { ...counted, reads: [...counted.reads, readOf("work")] }
  expect(amounts(pageFor(quiet))).toEqual([
    ["Claude Code", "$2.00", "$2.00", "$0"],
    ["Codex", undefined, "not counted"],
  ])
})

test("what ran outside Banda in a shared folder is the Harness's, under no account", () => {
  const usage = {
    ...counted,
    rows: [
      ...counted.rows,
      { ...row(10, "claude", "opus", total(5, 1)), outside: true },
    ],
  }
  const [claude] = pageFor(usage).sections
  expect(claude).toMatchObject({ amount: "$7.00", outside: "$5.00" })
  expect(claude!.lines.map((l) => l.amount)).toEqual(["$2.00", "not counted"])
})

test("one login's entries are one line, and an account that is off or gone still has its own", () => {
  const usage = {
    ...counted,
    rows: [...rows, row(11, "gone", "opus", total(4, 1))],
  }
  const same = new Map([["claude", ["claude", "copy"]]])
  usage.rows.push(row(11, "copy", "opus", total(1, 1)))
  const groups = limitGroups(answer([views[0]!]), [], 0)
  const named = ["claude", "work", "codex", "gone", "copy"]
  const page = pageOf(usage, groups, accountsOf(list, named), same, "cost")
  expect(
    page.sections.map((s) => [
      s.title,
      s.lines.map((l) => [l.entry.name, l.entry.missing, l.amount]),
    ])
  ).toEqual([
    [
      "Claude Code",
      [
        ["Claude Code", "Limits unavailable", "$3.00"],
        ["Work", "Off", "$1.00"],
      ],
    ],
    ["Codex", [["Codex", "Off", "$0.50"]]],
    ["Removed accounts", [["gone", "Removed", "$4.00"]]],
  ])
  // Nothing falls out between the sum and the lines.
  expect(page.amount).toBe("$8.50")
})

test("where it went is by Task, the largest first, the rest as one and what ran outside Banda last", () => {
  const of = (id: string | undefined, cost: number) => ({
    ...row(10, "claude", "opus", total(cost, 1)),
    task: { project: "p", id },
  })
  const all = [
    row(10, "claude", "opus", total(50, 1)),
    of(undefined, 3),
    ...["a", "b", "c", "d"].map((id, at) => of(id, 10 + at)),
    of("a", 20),
  ]
  const parts = whereOf(all, "task", COST, () => "arc")
  expect(parts.map((p) => [p.name ?? p.key, p.value])).toEqual([
    ["a", 30],
    ["d", 13],
    ["c", 12],
    ["b", 11],
    ["Banda, for no Task", 3],
    ["Outside Banda", 50],
  ])
  expect(parts.at(-1)!.share).toBeCloseTo(50 / 119)
  const { shown, rest, outside } = folded(parts, 2)
  expect(shown.map((p) => p.key)).toEqual(["a", "d"])
  expect(rest).toMatchObject({ count: 3, value: 26 })
  expect(outside?.name).toBe("Outside Banda")
  // One that moved is named where it is now.
  const moved = {
    ...row(11, "claude", "opus", total(1, 1)),
    task: { project: "q", id: "a" },
  }
  const [there] = whereOf([...all, moved], "task", COST, () => "arc")
  expect(there!.row.task?.project).toBe("q")
  // One line more is no reason to fold.
  expect(folded(parts, 4)).toEqual({ shown: parts })
  expect(whereOf(all, "machine", COST, () => "arc")).toHaveLength(1)
})

test("a day with only unpriced requests is a gap, unlike a quiet day or an explicit zero", () => {
  const missing = { ...total(0, 100), unpriced: 3 }
  const some = [
    row(10, "claude", "priced", total(2, 100)),
    row(11, "claude", "new", missing),
    row(11, "claude", "unknown", { ...total(0, 0), requests: 0 }),
    row(12, "claude", "new", missing),
    row(12, "claude", "free", total(0, 100)),
  ]
  for (const rows of [some, [...some].reverse()]) {
    const days = daysOf(rows, series, COST, 10 * DAY, 14 * DAY)
    expect(days.map((day) => day.a0)).toEqual([2, null, 0, 0])
    expect(daysOf(rows, series, TOKENS, 10 * DAY, 14 * DAY)[1]?.a0).toBe(110)
  }
})
