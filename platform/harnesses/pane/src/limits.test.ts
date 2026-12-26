import type { Limits, LimitWindow } from "@banda/contract/harnesses"
import { usedOf } from "@banda/ui/hooks/use-starts-on"
import { lastDayWords } from "./usage"
import { DAY, HOUR, MINUTE } from "@banda/ui/lib/words"
import { expect, test } from "vitest"
import {
  awaiting,
  backWords,
  percent,
  limitGroups,
  elapsedOf,
  fullestWindow,
  onceOf,
  readAge,
  readAtOf,
  roomsOf,
  shareOf,
  shortName,
  someOut,
  tooltipOf,
  paceWords,
  remaining,
  resetWords,
  staleOf,
  toneOf,
} from "./limits"

const now = 10 * DAY
const weekly: LimitWindow = {
  id: "week",
  kind: "weekly",
  label: "Weekly",
  used: 80,
  lasts: 7 * DAY,
  resets_at: now + 3.5 * DAY,
}

test("a reset immediately empties the widget and stops its pace estimate", () => {
  expect(usedOf(weekly, now)).toBe(80)
  expect(elapsedOf(weekly, now)).toBe(50)
  expect(paceWords(weekly, now)).toMatch(/^At this pace, out .*, 2d 15h early$/)
  const reset = weekly.resets_at!
  expect(usedOf(weekly, reset)).toBe(0)
  expect(awaiting(weekly, reset)).toBe(true)
  expect(awaiting({ ...weekly, used: 0 }, now)).toBe(false)
  expect(awaiting({ ...weekly, resets_at: undefined }, now)).toBe(false)
  expect(elapsedOf(weekly, reset)).toBeUndefined()
  expect(paceWords(weekly, reset)).toBeUndefined()
  expect(resetWords(weekly, reset)).toContain("awaiting read")
  expect(tooltipOf([{ ...codex, windows: [weekly] }], reset)).toBe(
    "Codex: Weekly 0% (awaiting read)"
  )
})

test("pace needs a known start and a week ahead of even spending", () => {
  expect(paceWords({ ...weekly, used: 54 }, now)).toBeUndefined()
  expect(paceWords({ ...weekly, used: 100 }, now)).toBeUndefined()
  expect(elapsedOf({ ...weekly, lasts: undefined }, now)).toBeUndefined()
  expect(paceWords({ ...weekly, resets_at: undefined }, now)).toBeUndefined()
  expect(elapsedOf(weekly, now - 10 * DAY)).toBe(0)
})

test("warnings respect the configured threshold and a full window is always red", () => {
  expect(toneOf(79, 80)).toBeUndefined()
  expect(toneOf(80, 80)).toBe("text-warning")
  expect(toneOf(80, 90)).toBeUndefined()
  expect(toneOf(100, 100)).toBe("text-destructive")
  expect(usedOf({ ...weekly, used: 110 }, now)).toBe(100)
})

test("only failed reads older than half an hour dim the widget", () => {
  const limits: Limits = {
    harness: "codex",
    name: "Codex",
    windows: [weekly],
    read_at: now - HOUR,
  }
  expect(staleOf(limits, now)).toBe(false)
  expect(staleOf({ ...limits, failed: { at: now, why: "Offline" } }, now)).toBe(
    true
  )
  expect(
    staleOf(
      { ...limits, read_at: now, failed: { at: now, why: "Offline" } },
      now
    )
  ).toBe(false)
})

test("reset words handle full, unknown and minute boundaries", () => {
  expect(resetWords({ ...weekly, used: 100 }, now)).toBe("back in 3d 12h")
  expect(resetWords({ ...weekly, resets_at: undefined }, now)).toBe(
    "Reset unknown"
  )
  expect(remaining(now + HOUR + 14 * MINUTE, now)).toBe("1h 14m")
  expect(remaining(now + HOUR, now)).toBe("1h")
  expect(remaining(now + 2 * DAY, now)).toBe("2d")
  expect(readAge(now, now)).toBe("now")
  expect(readAge(now - 2 * MINUTE, now)).toBe("2m ago")
  expect(readAge(now - 8 * DAY, now)).not.toContain("ago")
})

const session: LimitWindow = {
  id: "session",
  kind: "session",
  label: "Session",
  used: 38,
  lasts: 5 * HOUR,
  resets_at: now + 2 * HOUR,
}
const account = (
  harness: string,
  name: string,
  kind: string,
  used: [number, number]
): Limits => ({
  harness,
  name,
  kind,
  title: { claude: "Claude Code", codex: "Codex" }[kind],
  windows: [
    { ...session, used: used[0], resets_at: now + HOUR + 12 * MINUTE },
    { ...weekly, used: used[1] },
  ],
  read_at: now - 2 * MINUTE,
})
const personal = account("claude", "Personal", "claude", [38, 74])
const work = account("claude-work", "Work", "claude", [100, 46])
const codex = account("codex", "Codex", "codex", [3, 4])

test("the share is the fullest Harness's account with the most room", () => {
  const rooms = roomsOf([personal, work, codex], now)
  expect(rooms.map((r) => [r.harness, r.best.name, r.share])).toEqual([
    ["Claude Code", "Personal", 74],
    ["Codex", "Codex", 4],
  ])
  expect(shareOf([personal, work, codex], now)?.share).toBe(74)
  // Every account of a Harness out: the widget says so.
  expect(shareOf([work, codex], now)?.share).toBe(100)
  expect(shareOf([{ ...codex, windows: [] }], now)).toBeUndefined()
})

test("an account out while another of its Harness has room is marked", () => {
  expect(someOut([personal, work, codex], now)).toBe(true)
  expect(someOut([work, codex], now)).toBe(false)
  expect(someOut([personal, codex], now)).toBe(false)
})

test("an account's line shows its fullest limit, of equals the longest", () => {
  const shown = (...windows: LimitWindow[]) =>
    fullestWindow({ ...personal, windows }, now)?.id
  expect(shown({ ...session, used: 90 }, weekly)).toBe(session.id)
  expect(shown({ ...session, used: 0 }, { ...weekly, used: 0 })).toBe("week")
  expect(shown()).toBeUndefined()
})

test("a subscription on two machines counts once, with the first that has it", () => {
  const mine = { ...personal, subscription: "one" }
  const theirs = { ...personal, harness: "claude-arc", subscription: "one" }
  const other = { ...work, subscription: "two" }
  const unnamed = { ...codex }
  expect(
    onceOf([
      [mine, unnamed],
      [theirs, other, unnamed],
    ])
  ).toEqual([
    [mine, unnamed],
    [other, unnamed],
  ])
})

test("one address on two machines joins nothing: Antigravity's, or one an older Banda says", () => {
  const agy = { ...codex, harness: "agy", kind: "antigravity" }
  const here = { ...agy, email: "p@example.com" }
  const there = { ...here, windows: work.windows }
  expect(onceOf([[here], [there]])).toEqual([[here], [there]])
  const named = { ...personal, email: "p@example.com", subscription: "one" }
  const older = { ...personal, email: "p@example.com" }
  expect(onceOf([[named], [older]])).toEqual([[named], [older]])
})

test("a fresher successful reading keeps the first machine's account and leaves both snapshots intact", () => {
  const here = {
    ...personal,
    subscription: "one",
    also: ["work"],
    failed: { at: now, why: "Offline" },
  }
  const there = {
    ...work,
    subscription: "one",
    email: "p@example.com",
    read_at: now,
  }
  const [ours, others] = onceOf([[here], [there]])
  expect(ours?.[0]).toMatchObject({
    harness: here.harness,
    name: here.name,
    also: here.also,
    windows: there.windows,
    email: there.email,
    read_at: now,
    failed: undefined,
  })
  expect(others).toEqual([])
  expect(here.failed.why).toBe("Offline")
  expect(there.also).toBeUndefined()
  // One that never worked there replaces nothing.
  const never = {
    ...there,
    windows: [],
    read_at: undefined,
    email: undefined,
    failed: here.failed,
  }
  expect(onceOf([[here], [never]])[0]).toEqual([here])
})

test("a cached limit stays on its own machine and never replaces an online copy", () => {
  const online = { ...personal, subscription: "one" }
  const cached = { ...work, subscription: "one", read_at: now }
  expect(onceOf([[online], [cached, codex]], { away: [false, true] })).toEqual([
    [online],
    [codex],
  ])
  expect(onceOf([[cached, codex], [online]], { away: [true, false] })).toEqual([
    [codex],
    [online],
  ])
})

test("the hover line names each account under its Harness", () => {
  expect(tooltipOf([personal, work, codex], now)).toBe(
    "Claude Code: Personal Weekly 74% · Work out, back in 1h 12m · Codex: Weekly 4%"
  )
  expect(
    tooltipOf([{ ...codex, failed: { at: now, why: "Offline" } }], now)
  ).toBe("Codex: Weekly 4% (Offline)")
  expect(
    backWords(
      { ...work, windows: [{ ...session, used: 100, resets_at: undefined }] },
      now
    )
  ).toBe("out")
})

test("a Harness's name is short on the bar", () => {
  expect(shortName("Claude Code")).toBe("Claude")
})

test("the foot says usage over the last 24 hours only while it is read and holds some", () => {
  const usage = {
    at: 0,
    reading: true,
    counting: false,
    since: 0,
    until: 0,
    price_revision: "",
    rows: [],
    reads: [],
    total: {
      tokens: { input: 1e6, cache_read: 1.8e6, cache_write: 1e5, output: 1e5 },
      sessions: 3,
      prompts: 9,
      requests: 40,
      cost_usd: 9.2,
      unpriced: 0,
    },
  }
  expect(lastDayWords(usage)).toBe("Last 24h · $9.20")
  expect(lastDayWords({ ...usage, reading: false })).toBeUndefined()
  expect(lastDayWords({ ...usage, counting: true })).toContain("Partial")
  expect(lastDayWords(undefined)).toBeUndefined()
  expect(
    lastDayWords({
      ...usage,
      total: { ...usage.total, unpriced: 40, cost_usd: 0 },
    })
  ).toBe("Last 24h · 3.0M tokens, unpriced")
  expect(
    lastDayWords({ ...usage, total: { ...usage.total, unpriced: 3 } })
  ).toBe("Last 24h · $9.20 · Partial")
  expect(
    lastDayWords({
      ...usage,
      reads: [{ harness: "work", name: "Work", read_at: null, problems: [] }],
    })
  ).toContain("Partial")
  expect(readAtOf([personal, { ...codex, read_at: now - HOUR }])).toBe(
    now - HOUR
  )
})

test("rounding cannot turn a small use into a fresh or spent window", () => {
  expect([0, 0.1, 49.8, 99.5, 100].map(percent)).toEqual([
    "0%",
    "<1%",
    "50%",
    ">99%",
    "100%",
  ])
})

test("one section per Harness, and one word over its lines where all show the same limit", () => {
  const full = { ...weekly, used: 100 }
  const known = [
    {
      ...personal,
      plan: "Max",
      windows: [weekly, session, { ...full, id: "model" }],
    },
    codex,
    { ...work, plan: "Pro", windows: [full, { ...full, id: "model" }] },
  ]
  const groups = limitGroups(undefined, known, now)
  expect(groups.map((g) => g.title)).toEqual(["Claude Code", "Codex"])
  expect(groups[0]?.plan).toBeUndefined()
  expect(groups[0]?.window).toBe("Weekly")
  const other = { ...session, used: 100 }
  const mixed = [{ ...personal, windows: [weekly, other] }, known[2]!]
  expect(limitGroups(undefined, mixed, now)[0]?.window).toBeUndefined()
  expect(groups[0]?.accounts[0]?.limits?.windows).toHaveLength(3)
})
