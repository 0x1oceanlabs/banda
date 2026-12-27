import { describe, expect, test } from "vitest"
import type { HarnessView, Limits } from "@banda/contract/harnesses"
import {
  accountsOn,
  keptBy,
  modelsLeft,
  movesOf,
  stepped,
  stoppedOn,
  waysOn,
} from "./moves"

const entry = (id: string, sessions: string, enabled = true): HarnessView => ({
  id,
  name: id,
  short: id,
  enabled,
  command: [],
  env: [],
  harness: sessions,
  kind: "subscription",
  mark: id[0].toUpperCase(),
  colour: 0,
  sessions,
  signs_in: false,
})

const limits = (harness: string, ...used: number[]): Limits => ({
  harness,
  name: harness,
  windows: used.map((used) => ({
    used,
    resets_at: 2_000,
  })) as Limits["windows"],
})

const list = [
  entry("claude", "claude"),
  entry("work", "claude"),
  entry("off", "claude", false),
  entry("codex", "codex"),
]

describe("movesOf", () => {
  test("the Harness's accounts first, then the others, with their room", () => {
    const { same, others } = movesOf(
      list,
      "claude",
      ["claude"],
      [limits("work", 40, 100), limits("codex", 12)],
      1_000
    )
    expect(same.map((move) => move.harness.id)).toEqual(["claude", "work"])
    expect(same[0].on).toBe(true)
    expect(same[1]).toMatchObject({ fullest: 100, out: { until: 2_000 } })
    expect(
      others.map((move) => [move.harness.id, move.fullest, move.back])
    ).toEqual([["codex", 12, false]])
  })

  test("a Harness the Thread ran on before is a way back", () => {
    const { others } = movesOf(list, "work", ["codex", "work"], [], 0)
    expect(others[0]).toMatchObject({ back: true, same: false })
  })
})

describe("a limit of one model (#5570)", () => {
  /** Fable's week and Opus's, spent as said, and what the machine knows of
   * each model by them. */
  const read = (spent: { fable?: number; opus?: number }): Limits => {
    const of = (model: string, resets_at?: number) => ({
      id: model,
      kind: "weekly" as const,
      label: `Weekly \u00b7 ${model}`,
      used: resets_at === undefined ? 10 : 100,
      resets_at,
    })
    const known = (model: "fable" | "opus") => ({
      model,
      name: model === "opus" ? "Opus 5.5" : "Fable 5.2",
      out: spent[model] !== undefined,
      spent: spent[model] === undefined ? undefined : [model],
    })
    return {
      ...limits("claude", 40),
      also: ["work"],
      windows: [
        ...limits("claude", 40).windows,
        of("fable", spent.fable),
        of("opus", spent.opus),
      ],
      models: [
        { ...known("opus"), model: "default" },
        known("fable"),
        known("opus"),
        { model: "sonnet", name: "Sonnet 5.6", out: false },
      ],
    }
  }
  const offered = [
    { value: "default", name: "Opus 5.5" },
    { value: "fable", name: "Fable 5.2" },
    { value: "opus", name: "Opus 5.5" },
    { value: "sonnet", name: "Sonnet 5.6" },
    { value: "opusplan", name: "Opus Plan" },
  ]
  const one = (value: string | undefined) =>
    offered.find((model) => model.value === value)
  const moves = (runs: string | undefined, of: Limits) =>
    movesOf(list, "claude", [], [of], 1_000, one(runs)).same
  const left = (runs: string | undefined, of: Limits) =>
    modelsLeft(offered, "work", one(runs), [of]).map((one) => one.value)
  const fable = read({ fable: 5_000 })

  test("puts its account out for a Task that runs it alone", () => {
    const out = { until: 5_000, window: "Weekly \u00b7 fable" }
    expect(moves("fable", fable)[0]).toMatchObject({ fullest: 100, out })
    for (const one of moves("opus", fable))
      expect(one).toMatchObject({ fullest: 40, out: undefined, partly: true })
    // Whatever a Thread runs, others of the account's may find it out.
    expect(moves(undefined, fable)[0].partly).toBe(true)
    // Not known which it runs, or whether that is out, it may be this one.
    expect(moves(undefined, fable)[0].out).toEqual(out)
    expect(moves("opusplan", fable)[0].out).toEqual(out)
  })

  test("two spent say each its own", () => {
    const both = read({ fable: 5_000, opus: 2_000 })
    expect(moves("opus", both)[0].out).toEqual({
      until: 2_000,
      window: "Weekly \u00b7 opus",
    })
    expect(left("opus", both)).toEqual(["sonnet"])
  })

  test("one that only a refused turn says is out may be picked, and is not suggested", () => {
    const refused = {
      ...read({}),
      models: [
        { model: "opus", name: "Opus 5.5", out: true },
        { model: "sonnet", name: "Sonnet 5.6", out: false },
      ],
    }
    const [, twin] = moves("opus", refused)
    expect(twin).toMatchObject({ out: undefined, refused: true, partly: true })
    expect(waysOn([twin], [])).toEqual([])
    expect(left("opus", refused)).toEqual(["sonnet"])
  })

  test("the others with room are named as the machine says, each model once", () => {
    expect(left("fable", fable)).toEqual(["opus", "sonnet"])
    expect(left("fable", { ...fable, models: undefined })).toEqual([])
    // Picked since the limit, it is the one to go on with.
    expect(left("opus", fable)).toEqual(["opus"])
    // Not known to be out, it is not said to be.
    expect(left("opusplan", fable)).toEqual([])
    expect(left(undefined, fable)).toEqual([])
  })

  test("another account's word for the same model, and its own default, are its own", () => {
    const by = (runs: { value: string; name: string }) =>
      movesOf(list, "claude", [], [fable], 1_000, runs).same[0].out
    expect(by({ value: "claude-opus-5-5", name: "Opus 5.5" })).toBeUndefined()
    // Its default is Opus here, whatever the Thread's was.
    expect(by({ value: "default", name: "Fable 5.2" })).toBeUndefined()
    const other = {
      ...fable,
      models: fable.models?.filter((one) => one.model !== "default"),
    }
    const [move] = movesOf(list, "claude", [], [other], 1_000, offered[0]).same
    expect(move.out).toBeDefined()
    // Named as the account it is on now has it.
    const names = [{ value: "default", name: "Sonnet 5.6" }]
    expect(modelsLeft(names, "work", one("fable"), [fable])).toEqual([
      { value: "default", name: "Opus 5.5" },
    ])
  })

  test("an account that is stopped itself has no model to go on with", () => {
    const { same, others } = movesOf(list, "claude", [], [fable], 1_000)
    const models = [{ value: "opus", name: "Opus" }]
    const stopped = { same, others, confirm: false, title: "", models }
    expect(stoppedOn(stopped).models).toBeUndefined()
  })
})

describe("stoppedOn", () => {
  const ways = (...read: Limits[]) => {
    const more = [...list, entry("home", "claude")]
    const moves = movesOf(more, "claude", [], read, 1_000)
    const { same, others } = stoppedOn({ ...moves, confirm: false, title: "" })
    return waysOn(same, others, "work").map((move) => move.harness.id)
  }

  test("an entry of the stopped account's subscription is no way on", () => {
    const shared = { ...limits("claude", 10), also: ["work"] }
    expect(ways(shared)).toEqual(["home", "codex"])
  })

  test("limits not known join no entries", () => {
    expect(ways()).toEqual(["work", "codex"])
    expect(ways(limits("claude", 10))).toEqual(["work", "codex"])
  })
})

describe("stepped", () => {
  test("the next account round the list, past one that is out", () => {
    const three = [entry("a", "c"), entry("b", "c"), entry("d", "c")]
    const { same } = movesOf(three, "a", [], [limits("b", 100)], 0)
    expect(stepped(same, 1)?.harness.id).toBe("d")
    expect(stepped(same, -1)?.harness.id).toBe("d")
    expect(
      stepped(movesOf([entry("a", "c")], "a", [], [], 0).same, 1)
    ).toBeUndefined()
  })
})

describe("waysOn", () => {
  const four = [...list, entry("home", "claude")]
  const out = [limits("claude", 100), limits("work", 60), limits("home", 20)]
  const ids = (ways: ReturnType<typeof waysOn>) =>
    ways.map((move) => move.harness.id)

  test("the account of its Harness with the most room first, then another Harness", () => {
    const { same, others } = movesOf(four, "claude", [], out, 1_000)
    expect(ids(waysOn(same, others))).toEqual(["home", "codex"])
  })

  test("the fallback first, when it has room", () => {
    const { same, others } = movesOf(four, "claude", [], out, 1_000)
    expect(ids(waysOn(same, others, "codex"))).toEqual(["codex", "home"])
    expect(ids(waysOn(same, others, "claude"))).toEqual(["home", "codex"])
  })

  test("another Harness when every account of its own is out", () => {
    const { same, others } = movesOf(
      list,
      "claude",
      [],
      [limits("claude", 100), limits("work", 100)],
      1_000
    )
    expect(ids(waysOn(same, others))).toEqual(["codex"])
  })

  test("a Harness whose limits say room before one whose limits are not read", () => {
    const { same, others } = movesOf(
      [entry("opencode", "opencode"), ...list],
      "claude",
      [],
      [limits("claude", 100), limits("work", 100), limits("codex", 23)],
      1_000
    )
    expect(ids(waysOn(same, others))).toEqual(["codex"])
  })
})

describe("accountsOn", () => {
  test("every account but the one the Thread is on, by Harness, the suggestion and its Harness first (#3996)", () => {
    const four = [...list, entry("codex-work", "codex")]
    const moves = movesOf(
      four,
      "claude",
      ["claude"],
      [limits("work", 100)],
      1_000
    )
    const codex = moves.others[0]
    const listed = accountsOn(moves, codex).map(([harness, rows]) => [
      harness,
      rows.map((move) => move.harness.id),
    ])
    expect(listed).toEqual([
      ["codex", ["codex", "codex-work"]],
      ["claude", ["work"]],
    ])
    // Every account out, nothing suggested: the list stands alone.
    expect(accountsOn(moves).map(([harness]) => harness)).toEqual([
      "claude",
      "codex",
    ])
  })

  test("each says what a move to it keeps", () => {
    const { same, others } = movesOf(list, "claude", ["codex"], [], 0)
    expect(keptBy(same[1])).toBe("The same session, nothing lost")
    expect(keptBy(others[0])).toBe("Goes back to its own session")
    expect(keptBy(movesOf(list, "claude", [], [], 0).others[0])).toBe(
      "Gets the Task's history"
    )
  })
})
