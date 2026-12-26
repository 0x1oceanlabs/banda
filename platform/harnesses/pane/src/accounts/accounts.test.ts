import { expect, test } from "vitest"
import type { Engine } from "@banda/contract"
import type {
  HarnessView,
  Limits,
  Setup,
  StartsOn,
} from "@banda/contract/harnesses"
import { DAY, HOUR } from "@banda/ui/lib/words"
import {
  addBuiltIn,
  byAgent,
  cardWindows,
  gatewaysOf,
  groupsOf,
  lastWords,
  measured,
  machineAccounts,
  limitPreview,
  limitNote,
  limitsFor,
  startFailed,
  startSummary,
  pickStart,
  refusedOf,
  threadsWords,
  whoWords,
} from "./accounts"
import { connectRows } from "./setup/use-setup"
import { usedOf } from "@banda/ui/hooks/use-starts-on"

const entry = (id: string, harness: string, name = id): HarnessView => ({
  id,
  name,
  short: name,
  enabled: true,
  command: [],
  env: [],
  harness,
  kind: "subscription",
  mark: name[0]!,
  colour: 0,
  sessions: harness,
  signs_in: false,
})

test("the accounts go by Harness, each where its first entry stands, as their machine names it", () => {
  const next = { id: "", name: "", colour: 1 }
  const groups = groupsOf({
    accounts: [
      entry("claude", "claude", "Work"),
      entry("codex", "codex"),
      entry("personal", "claude", "Personal"),
      entry("gemini", "gemini", "Gemini CLI"),
    ],
    harnesses: [
      { id: "claude", title: "Claude Code", next, models: [] },
      { id: "codex", title: "Codex", next, models: [] },
      { id: "gemini", title: "Gemini CLI", next, models: [] },
    ],
  })
  expect(
    groups.map(({ harness, name, accounts }) => [
      harness,
      name,
      accounts.map((one) => one.id),
    ])
  ).toEqual([
    // Claude Code's own entry renamed Work still heads Claude Code.
    ["claude", "Claude Code", ["claude", "personal"]],
    ["codex", "Codex", ["codex"]],
    ["gemini", "Gemini CLI", ["gemini"]],
  ])
})

const limits = (over: Partial<Limits> = {}): Limits => ({
  harness: "claude",
  name: "Work",
  windows: [
    { id: "five_hour", kind: "session", label: "Session", used: 40 },
    { id: "seven_day", kind: "weekly", label: "Weekly", used: 120 },
    { id: "opus", kind: "weekly", label: "Weekly · Opus", used: 10 },
  ],
  ...over,
})

test("a card shows the plan and email, from the limits or the sign-in", () => {
  const who = { signed_in: true, label: "Claude Max", email: "a@b.c" }
  expect(whoWords(limits({ plan: "Max 20x" }), who)).toBe("Max 20x · a@b.c")
  expect(whoWords(undefined, who)).toBe("Claude Max · a@b.c")
  expect(whoWords(limits({ email: "x@y.z" }), undefined)).toBe("x@y.z")
  // The limits of an older Banda may still have the different account's.
  const another = { signed_in: true, label: "Max", email_of_another: true }
  expect(whoWords(limits({ email: "x@y.z" }), another)).toBe(
    "Max · email not known"
  )
  // An email nobody said is not said to be a different account's.
  expect(whoWords(undefined, { signed_in: true, label: "Max" })).toBe("Max")
  // No one signed in says no plan of its own.
  expect(whoWords(undefined, { signed_in: false, label: "" })).toBeUndefined()
})

test("a card shows the account's own two windows, and a passed reset as empty", () => {
  expect(cardWindows(limits()).map((w) => w.label)).toEqual([
    "Session",
    "Weekly",
  ])
  expect(cardWindows(undefined)).toEqual([])
  const now = 1_000
  expect(usedOf({ ...limits().windows[1]!, resets_at: 2_000 }, now)).toBe(100)
  expect(usedOf({ ...limits().windows[0]!, resets_at: 500 }, now)).toBe(0)
})

test("its Threads and its last use, in words", () => {
  expect(threadsWords(0)).toBe("No Tasks")
  expect(threadsWords(1)).toBe("1 Task")
  expect(threadsWords(4)).toBe("4 Tasks")
  const now = new Date(2026, 10, 11, 15).getTime()
  expect(lastWords(undefined, now)).toBe("Not used yet")
  expect(lastWords(now - 10_000, now)).toBe("Used now")
  expect(lastWords(now - 2 * HOUR, now)).toBe("Used 2h ago")
  expect(lastWords(now - 30 * DAY, now)).toMatch(/^Used Oct 12$/)
})

test("the default and the fallback are chosen through the engine it is handed", async () => {
  const asked: unknown[] = []
  const engine = {
    command: (method: string, params: unknown) => {
      asked.push([method, params])
      return Promise.resolve(null)
    },
  } as unknown as Engine
  expect(await pickStart(engine, "account", "work")).toEqual([])
  await pickStart(engine, "fallback", undefined)
  expect(asked).toEqual([
    ["harnesses.set_start", { role: "account", harness: "work" }],
    ["harnesses.set_start", { role: "fallback" }],
  ])
})

test("a gateway account offers the gateways its Harness speaks to", () => {
  const ids = (harness: string) => gatewaysOf(harness).map((one) => one.id)
  expect(ids("claude")).toEqual([
    "openrouter",
    "zai",
    "kimi",
    "litellm",
    "gateway",
  ])
  expect(ids("codex")).toEqual(["openrouter", "litellm", "gateway"])
})

test("one Agent keeps equal IDs, enablement and setup on their own machines", () => {
  const account = entry("work", "codex")
  const groups = byAgent([
    { key: "mac", answer: { accounts: [account], harnesses: [] } },
    {
      key: "box",
      answer: {
        accounts: [{ ...account, enabled: false }],
        harnesses: [],
        available: [entry("grok", "grok")],
      },
    },
    {
      key: "other",
      answer: {
        accounts: [],
        harnesses: [],
        available: [entry("codex", "codex")],
      },
    },
  ])
  expect(
    groups.map(([id, rows]) => [
      id,
      rows.map((row) => [
        row.target.key,
        row.available,
        row.accounts.map((account) => account.enabled),
      ]),
    ])
  ).toEqual([
    [
      "codex",
      [
        ["mac", false, [true]],
        ["box", false, [false]],
        ["other", true, []],
      ],
    ],
    ["grok", [["box", true, []]]],
  ])
})

const waiting = (harness: string): Setup => ({
  harness,
  name: harness,
  steps: [{ id: "install", name: harness, says: "", state: "waiting" }],
  running: false,
  ready: false,
  output: "",
})

test("first setup offers the full catalog for a clean install and a saved two-entry list", () => {
  const accounts = ["claude", "codex", "antigravity", "grok"].map((id) =>
    entry(id, id)
  )
  const list = {
    at: 1,
    accounts,
    harnesses: [],
    setup_notes: { antigravity: "Separate CLI" },
  }
  const setups = Object.fromEntries(accounts.map(({ id }) => [id, waiting(id)]))
  const clean = connectRows(list, setups)
  expect(clean.map((row) => row.account)).toEqual(accounts)
  expect(clean.every((row) => row.setup)).toBe(true)
  const older = { ...list, accounts: accounts.slice(0, 2) }
  const first = { claude: setups.claude!, codex: setups.codex! }
  expect(connectRows(older, first)).toEqual(clean.slice(0, 2))
  const offered = connectRows({ ...older, available: accounts.slice(2) }, first)
  expect(offered.map((row) => row.account)).toEqual(accounts)
  expect(offered[2]).toEqual({ account: accounts[2], note: "Separate CLI" })
  expect(offered[3]?.setup).toBeUndefined()
  // The list can update before the new setup stream answers.
  const added = { ...list, accounts: accounts.slice(0, 3) }
  expect(connectRows(added, first, "antigravity")[2]).toEqual({
    ...offered[2],
    checking: true,
  })
  expect(connectRows(added, setups, "antigravity")[2]).toEqual(clean[2])
})

test("first setup skips disabled entries, groups profiles and keeps the selected sheet through readiness", () => {
  const accounts = [
    { ...entry("disabled", "off"), enabled: false },
    entry("work", "one"),
    entry("home", "one"),
    entry("other", "two"),
  ]
  const list = { at: 1, accounts, harnesses: [] }
  const all = {
    work: waiting("work"),
    home: waiting("home"),
    other: waiting("other"),
  }
  expect(connectRows(list, all).map((row) => row.account.id)).toEqual([
    "work",
    "other",
  ])
  const ready = { ...all, home: { ...all.home, ready: true } }
  expect(connectRows(list, ready)).toEqual([])
  expect(connectRows(list, ready, "disabled")).toEqual([])
  expect(connectRows(list, ready, "work")).toHaveLength(2)
  expect(
    connectRows(
      list,
      { ...all, other: { ...all.other, ready: true } },
      "other"
    )[1]?.setup?.ready
  ).toBe(true)
})

test("adding calls only the selected machine's settings writer and passes a refusal back", async () => {
  const calls: unknown[] = []
  const engine = {
    command: (...args: unknown[]) => {
      calls.push(args)
      return Promise.reject(new Error("Away"))
    },
  } as unknown as Engine
  await expect(addBuiltIn(engine, "grok")).rejects.toThrow("Away")
  expect(calls).toEqual([
    [
      "keys.settings_set",
      {
        file: "harnesses.toml",
        key: "harness.grok.enabled",
        value: "true",
      },
    ],
  ])
})

test("an unanswered setup does not hide another row or offer to add an existing entry", () => {
  const first = entry("slow", "slow")
  const second = entry("working", "working")
  const list = { at: 1, accounts: [first, second], harnesses: [] }
  expect(connectRows(list, {})).toEqual([])
  const working = waiting(second.id)
  expect(connectRows(list, { working })).toEqual([
    { account: first, checking: true },
    { account: second, setup: working },
  ])
  expect(connectRows(list, { working: { ...working, ready: true } })).toEqual(
    []
  )
  expect(
    connectRows(list, {
      slow: { ...waiting(first.id), sign_in_unknown: true },
      working,
    })
  ).toHaveLength(2)
})

test("only explicit aliases on the selected machine share a reading", () => {
  const local = limits({ also: ["work"], email: "demo@example.invalid" })
  const other = limits({ harness: "work", windows: [], email: local.email })
  expect(limitsFor([local], "work")).toBe(local)
  expect(limitsFor([other], "work")).toBe(other)
  expect(limitsFor([other], "claude")).toBeUndefined()
  expect(limitNote(local, "work")).toBe("Shares limits with Work")
})

test("a measured zero, a missing reader and a failed refresh have different words", () => {
  const zero = limits({
    windows: [{ id: "week", kind: "weekly", label: "Weekly", used: 0 }],
  })
  const failed = { at: 123, why: "timeout" }
  expect(limitNote(zero, "claude")).toBeUndefined()
  expect(measured(zero.windows[0]!, 100)).toBe(0)
  expect(measured({ ...zero.windows[0]!, resets_at: 100 }, 100)).toBeUndefined()
  expect(limitNote(undefined, "grok")).toBe("Limits unavailable")
  expect(limitNote(limits({ windows: [] }), "claude")).toBe("Checking limits…")
  expect(limitNote(limits({ windows: [], note: "API key" }), "claude")).toBe(
    "API key"
  )
  expect(limitNote(limits({ windows: [], failed }), "claude")).toContain(
    "Limits unavailable"
  )
  expect(limitNote({ ...zero, failed }, "claude")).toContain("Last known")
})

test("a collapsed Agent shows the fullest measured window, even after another resets", () => {
  const hour = {
    id: "hour",
    kind: "session" as const,
    label: "Hour",
    used: 12,
    resets_at: 20,
  }
  const week = {
    id: "week",
    kind: "weekly" as const,
    label: "Week",
    used: 100,
    resets_at: 50,
  }
  for (const windows of [
    [hour, week],
    [week, hour],
  ]) {
    expect(limitPreview(limits({ windows }), 10)).toBe("Week · 100%")
    expect(limitPreview(limits({ windows }), 20)).toBe("Week · 100%")
    expect(limitPreview(limits({ windows }), 50)).toBe("Awaiting update")
  }
  expect(
    limitPreview(limits({ windows: [hour, { ...week, used: 0 }] }), 20)
  ).toBe("Week · 0%")
})

test("a member's own start needs no machine default and is never offered as one", () => {
  const mine = { ...entry("mine", "codex", "Mine"), person: "ann" }
  const shared = entry("work", "claude")
  expect(
    machineAccounts([
      mine,
      shared,
      { ...entry("off", "codex"), enabled: false },
    ])
  ).toEqual([shared])
  expect(machineAccounts([mine])).toEqual([])
  expect(
    startSummary(
      { default: "mine", id: "mine", fallback: false },
      [mine],
      {},
      []
    ).title
  ).toBe("New Tasks start on Mine")
})

test("the summary follows the actual start, even for a member, without guessing a sign-out", () => {
  const accounts = [
    entry("claude", "claude", "Work"),
    entry("second", "claude", "Home"),
    entry("mine", "codex", "Mine"),
  ]
  const roles = { default: "claude", fallback: "second" }
  const base = { default: "claude", id: "claude", fallback: false }
  const out = { until: Date.now() + HOUR }
  const shared = [limits({ also: ["second"] })]
  expect(startSummary(base, accounts, roles, shared)).toEqual({
    title: "New Tasks start on Work",
  })
  expect(
    startSummary(
      { ...base, default: "mine", id: "mine" },
      accounts,
      roles,
      shared
    ).title
  ).toBe("New Tasks start on Mine")
  expect(
    startSummary({ ...base, out }, accounts, roles, shared).detail
  ).toContain("Both accounts share")
  const using = startSummary(
    { ...base, out, id: "second", fallback: true },
    accounts,
    roles,
    []
  )
  expect(using.title).toBe("New Tasks start on Home")
  expect(using.detail).toMatch(/ Home’s limits are not known\.$/)
  expect(using.detail).toContain("resets")
  expect(startSummary({ ...base, out }, accounts, roles, []).detail).toContain(
    "Check the sign-in and limits for Home"
  )
  expect(
    startSummary(
      { ...base, out: { signed_out: true } },
      accounts,
      roles,
      shared
    ).detail
  ).toContain("sign-in for Work")
  expect(
    startSummary({ ...base, out }, accounts, { default: "claude" }, []).detail
  ).toContain("No fallback selected")
  expect(
    startSummary(
      { ...base, out, id: "mine", default: "mine" },
      accounts,
      roles,
      shared
    ).detail
  ).not.toContain("share")
})

test("a stopped account is said as one, with no reset", () => {
  const accounts = [
    entry("claude", "claude", "Work"),
    entry("second", "claude", "Home"),
  ]
  const roles = { default: "claude", fallback: "second" }
  const detail = (starts: Partial<StartsOn>, of = roles, also?: string[]) =>
    startSummary(
      { default: "claude", id: "claude", fallback: false, ...starts },
      accounts,
      of,
      [limits({ also }), limits({ harness: "second" })]
    ).detail
  for (const [account, why] of [
    ["on_hold", "Work’s account is on hold."],
    ["billing", "Work’s account has a billing issue."],
  ] as const) {
    const out = { until: Date.now() + HOUR, account }
    expect(detail({ out, id: "second", fallback: true })).toBe(
      `${why} New Tasks try it again after a while, or once a turn on it goes through.`
    )
    expect(detail({ out })).toBe(
      `${why} Check the sign-in and limits for Home.`
    )
    expect(detail({ out }, roles, ["second"])).toBe(
      `${why} Home is on the same account.`
    )
    expect(detail({ out: { ...out, signed_out: true } })).toContain(
      "sign-in for Work"
    )
  }
})

test("a fallback whose limits Banda has none of says so, only while it is used", () => {
  const accounts = [
    entry("claude", "claude", "Work"),
    entry("agy", "antigravity", "Antigravity"),
  ]
  const roles = { default: "claude", fallback: "agy" }
  const back = { default: "claude", id: "claude", fallback: false }
  const used = { ...back, id: "agy", fallback: true, out: {} }
  const of = (more: Partial<Limits>) =>
    limits({ harness: "agy", windows: [], ...more })
  const detail = (reading?: readonly Limits[], starts: StartsOn = used) =>
    startSummary(starts, accounts, roles, reading).detail
  const why = "Work reached its limit."
  const said = `${why} Antigravity’s limits are not known.`
  const failed = { at: 1, why: "Antigravity answered no limits." }
  expect(detail([])).toBe(said)
  expect(detail([of({ failed })])).toBe(said)
  // Read since, it goes; so it does where only the last read failed.
  const { windows } = limits()
  expect(detail([of({ windows })])).toBe(why)
  expect(detail([of({ windows, failed })])).toBe(why)
  // Not answered yet, being read, or an API key, which has none.
  expect(detail(undefined)).toBe(why)
  expect(detail([of({ read_at: undefined })])).toBe(why)
  expect(detail([of({ note: "An API key has no limits." })])).toBe(why)
  // What it said before its last read failed is of no account now.
  const note = "No one is signed in to Antigravity."
  expect(detail([of({ note, failed })])).toBe(said)
  // Read of another entry of its account.
  const other = of({ harness: "agy-2", also: ["agy"], failed })
  expect(detail([other])).toBe(said)
  // The default's own read failed, of the account both share.
  expect(detail([limits({ also: ["agy"], windows: [], failed })])).toBe(why)
  for (const kind of ["api", "gateway"] as const) {
    const keyed = [accounts[0]!, { ...accounts[1]!, kind }]
    expect(startSummary(used, keyed, roles, []).detail).toBe(why)
  }
  // The default is back.
  expect(detail([], back)).toBeUndefined()
})

test("an Account whose Person may not ask who is signed in does not fail to start (#3804)", () => {
  const refused = (code: "forbidden" | "conflict") =>
    ({ state: "refused", refusal: { code, message: "No." } }) as const
  expect(startFailed(refused("forbidden"))).toBeUndefined()
  expect(startFailed(refused("conflict"))?.message).toBe("No.")
  expect(startFailed({ state: "loading" })).toBeUndefined()
})

test("a member is refused what is not theirs in the engine's words (#5526)", () => {
  const refused = { why: "Only the owner or an admin.", accounts: ["work"] }
  expect(refusedOf({ refused }, "work")).toBe(refused.why)
  expect(refusedOf({ refused }, "mine")).toBeUndefined()
  // An admin's, and an older engine's.
  expect(refusedOf({}, "work")).toBeUndefined()
})
