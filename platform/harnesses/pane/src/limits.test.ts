import type { LimitWindow } from "@banda/contract/harnesses"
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
  roomsOf,
  shareOf,
  shortName,
  limitless,
  outWords,
  tooltipOf,
  type Reading,
  paceWords,
  remaining,
  resetWords,
  staleOf,
  warns,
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
  expect(
    tooltipOf(roomsOf([{ ...codex, windows: [weekly] }], reset), reset)
  ).toBe("Codex 0% · awaiting read")
})

test("pace needs a known start and a week ahead of even spending", () => {
  expect(paceWords({ ...weekly, used: 54 }, now)).toBeUndefined()
  expect(paceWords({ ...weekly, used: 100 }, now)).toBeUndefined()
  expect(elapsedOf({ ...weekly, lasts: undefined }, now)).toBeUndefined()
  expect(paceWords({ ...weekly, resets_at: undefined }, now)).toBeUndefined()
  expect(elapsedOf(weekly, now - 10 * DAY)).toBe(0)
})

test("a limit warns only where it is near and out before its reset (ADR 0223)", () => {
  const tone = (used: number, warn?: number, other?: Partial<LimitWindow>) =>
    warns({ ...weekly, used, ...other }, now, warn)
  // Half its week has gone.
  expect(tone(79, 80)).toBe(false)
  expect(tone(80, 80)).toBe(true)
  expect(tone(80, 90)).toBe(false)
  expect(tone(99)).toBe(false)
  // As near, with what is left enough to its reset.
  const last = { resets_at: now + 0.7 * DAY }
  expect(tone(95, 80, last)).toBe(false)
  expect(tone(96, 80, last)).toBe(true)
  // Out is no warning: it says when it is back.
  expect(tone(100, 80, last)).toBe(false)
  // With no known pace, by its share alone.
  expect(tone(80, 80, { lasts: undefined })).toBe(true)
  expect(tone(100, 80, { resets_at: now })).toBe(false)
  expect(usedOf({ ...weekly, used: 110 }, now)).toBe(100)
})

test("each limit that warns says when it runs out, a session too", () => {
  const near = { ...session, used: 85 }
  expect(warns(near, now, 80)).toBe(true)
  expect(paceWords(near, now)).toMatch(/^At this pace, out .* early$/)
})

test("only failed reads older than half an hour dim the widget", () => {
  const limits: Reading = {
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
): Reading => ({
  harness,
  name,
  kind,
  title: { claude: "Claude Code", codex: "Codex" }[kind],
  windows: [
    { ...session, used: used[0], resets_at: now + HOUR + 12 * MINUTE },
    { ...weekly, used: used[1] },
  ],
  read_at: now - 2 * MINUTE,
  warn: 80,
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
  expect(shareOf(roomsOf([personal, work, codex], now))?.share).toBe(74)
  // Every account of a Harness out: the widget says so.
  expect(shareOf(roomsOf([work, codex], now))?.share).toBe(100)
  expect(shareOf(roomsOf([{ ...codex, windows: [] }], now))).toBeUndefined()
})

test("an account is judged by what its own machine warns at", () => {
  const near = { ...codex, windows: [{ ...weekly, used: 85 }] }
  const calls = (warn: number) => roomsOf([{ ...near, warn }], now)[0]?.call
  expect([80, 90].map(calls)).toEqual([1, 0])
})

test("the widget shows the Harness that runs out early before a fuller one that lasts", () => {
  const lasts = { ...weekly, used: 90, resets_at: now + 0.5 * DAY }
  const fuller = { ...personal, windows: [lasts] }
  const early = { ...codex, windows: [{ ...weekly, used: 85 }] }
  expect(shareOf(roomsOf([fuller, early], now))?.share).toBe(85)
  expect(shareOf(roomsOf([early, fuller], now))?.share).toBe(85)
  expect(shareOf(roomsOf([fuller, early, work], now))?.share).toBe(85)
  expect(shareOf(roomsOf([early, work], now))?.share).toBe(100)
})

test("a Harness is out while none of its accounts has room, until the first is back", () => {
  const later = {
    ...work,
    windows: [{ ...weekly, used: 100, resets_at: now + 2 * DAY }],
  }
  const none = { ...work, windows: [] }
  const words = (...limits: (Reading | undefined)[]) =>
    outWords(
      limits.map((limits) => ({ limits })),
      now
    )
  expect(words(personal, work)).toBeUndefined()
  expect(words(later, work, none)).toBe("out, back in 1h 12m")
  expect(words(none)).toBeUndefined()
  const unknown = { ...session, used: 100, resets_at: undefined }
  expect(words({ ...work, windows: [unknown] })).toBe("out")
  // An API key has no limits, and a gateway's are not known.
  expect(words(work, undefined)).toBeUndefined()
  const key = { ...none, unlimited: true }
  expect(words(work, key)).toBeUndefined()
  expect(shareOf(roomsOf([work, key], now))).toMatchObject({
    share: 100,
    call: 0,
  })
  expect(shareOf(roomsOf([work, none], now))?.call).toBe(2)
})

test("the accounts with no limit take a line for each reason, a name once with its machines", () => {
  const entry = (id: string, name: string, limits: Partial<Reading>) => ({
    id,
    name,
    harness: "claude",
    aliases: [],
    limits: { ...personal, name, windows: [], ...limits },
  })
  const note = "No one is signed in to Claude Code."
  const accounts = [
    entry("1", "C1", { note }),
    entry("2", "C2", { windows: [weekly] }),
    entry("3", "C3", { note }),
    entry("arc", "C1", { note }),
    entry("4", "C4", { failed: { at: now, why: "Offline" } }),
  ]
  expect(limitless(accounts)).toEqual([
    { says: note, names: "C1, C3" },
    { says: "Offline", names: "C4" },
  ])
  const on = { 1: "mac", arc: "arc away" } as Record<string, string>
  expect(limitless(accounts, ({ id }) => on[id])[0]?.names).toBe(
    "C1 (mac, arc away), C3"
  )
})

test("an account's line shows its fullest limit, of equals the longest", () => {
  const shown = (...windows: LimitWindow[]) =>
    fullestWindow({ ...personal, windows }, now)?.id
  expect(shown({ ...session, used: 90 }, weekly)).toBe(session.id)
  // The session lasts to its reset, and the week does not.
  const lasts = { ...session, used: 90, resets_at: now + 0.4 * HOUR }
  const account = { ...personal, windows: [lasts, weekly] }
  expect(fullestWindow(account, now)?.id).toBe("week")
  expect(shareOf(roomsOf([account], now))).toMatchObject({
    share: 80,
    call: 1,
  })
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

test("the words on hover have a line for each Harness: its best account, or when it is back", () => {
  expect(tooltipOf(roomsOf([personal, work, codex], now), now)).toBe(
    "Claude Code 74% · resets in 3d 12h\nCodex 4% · resets in 3d 12h"
  )
  expect(tooltipOf(roomsOf([work], now), now)).toBe(
    "Claude Code out, back in 1h 12m"
  )
  expect(
    tooltipOf(
      roomsOf(
        [{ ...codex, windows: [{ ...weekly, used: 4, resets_at: undefined }] }],
        now
      ),
      now
    )
  ).toBe("Codex 4%")
  expect(
    tooltipOf(
      roomsOf([{ ...codex, failed: { at: now, why: "Offline" } }], now),
      now
    )
  ).toBe("Codex 4% · resets in 3d 12h (Offline)")
  expect(backWords(undefined, now)).toBe("out")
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
  expect(lastDayWords(usage)).toBe("$9.20 in the last 24h")
  expect(lastDayWords({ ...usage, reading: false })).toBeUndefined()
  expect(lastDayWords({ ...usage, counting: true })).toContain("Partial")
  expect(lastDayWords(undefined)).toBeUndefined()
  expect(
    lastDayWords({
      ...usage,
      total: { ...usage.total, unpriced: 40, cost_usd: 0 },
    })
  ).toBe("3.0M tokens in the last 24h, unpriced")
  expect(
    lastDayWords({ ...usage, total: { ...usage.total, unpriced: 3 } })
  ).toBe("$9.20 in the last 24h · Partial")
  expect(
    lastDayWords({
      ...usage,
      reads: [{ harness: "work", name: "Work", read_at: null, problems: [] }],
    })
  ).toContain("Partial")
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
