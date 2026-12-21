import { expect, test } from "vitest"
import type { Engine } from "@banda/contract"
import type { HarnessView, Limits, Setup } from "@banda/contract/harnesses"
import { DAY, HOUR } from "@banda/ui/lib/words"
import {
  addBuiltIn,
  byAgent,
  cardWindows,
  gatewaysOf,
  groupsOf,
  lastWords,
  pickStart,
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
