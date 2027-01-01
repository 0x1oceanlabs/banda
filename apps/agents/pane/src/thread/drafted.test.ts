import type {
  HarnessOption,
  Mode,
  OwnMode,
  Settings,
} from "@banda/contract/agents"
import { expect, test } from "vitest"
import {
  choseOn,
  type Drafted,
  draftedOn,
  held,
  pickedIn,
  wentAway,
} from "./drafted"
import { DEFAULT_SETTINGS, NO_OFFER } from "./state"
import { isRead } from "./when-read"

const LISTED = [
  { id: "claude", harness: "claude" },
  { id: "work", harness: "claude" },
  { id: "team", harness: "claude" },
  { id: "codex", harness: "codex" },
]

/** A choice of models, each `value` or `value=name`, on the first, and of
 * three levels of effort. */
const models = (...values: string[]): HarnessOption[] => [
  {
    id: "model",
    name: "Model",
    category: "model",
    value: values[0]!.split("=")[0]!,
    choices: values.map((one) => {
      const [value, name = value] = one.split("=")
      return { value: value!, name: name! }
    }),
  },
  {
    id: "effort",
    name: "Effort",
    category: "thought_level",
    value: "medium",
    choices: ["low", "medium", "high"].map((value) => ({ value, name: value })),
  },
]

const OPTIONS: Record<string, HarnessOption[]> = {
  claude: models("opus", "fable", "haiku"),
  work: models("sonnet", "opus", "fable"),
  team: models("opus", "claude-haiku=haiku"),
  codex: models("gpt", "mini"),
}

/** What each account starts with itself. */
const OWN: Record<string, Settings> = {
  claude: { ...DEFAULT_SETTINGS, mode: "full_access" },
  work: { ...DEFAULT_SETTINGS, options: { effort: "medium" } },
  team: { ...DEFAULT_SETTINGS, options: { model: "opus" } },
  codex: DEFAULT_SETTINGS,
}

/** Of `options`, with a mode of its own, `e`. */
const offers = (options: HarnessOption[]) => ({
  options,
  plans: true,
  modes: [{ id: "e", name: "Edits" }],
})
const on = (id: string, drafted: Drafted) =>
  draftedOn(id, drafted, OWN[id]!, offers(OPTIONS[id]!), LISTED)
/** Sets `options`, and what `rest` says, over what shows on account `id`. */
const set = (
  id: string,
  drafted: Drafted,
  options: Settings["options"],
  rest: Partial<Settings> = {},
  again = false
) => {
  const was = on(id, drafted)
  const next = { ...was, ...rest, options: { ...was.options, ...options } }
  return choseOn(id, drafted, was, next, offers(OPTIONS[id]!), LISTED, again)
}
const asks = ({ picked }: Drafted) =>
  picked && [picked.harness, picked.model].join(" ")

test("a model picked asks where it starts, and goes along with the rest to an account of its Harness", () => {
  let drafted = set("claude", { by: {} }, { effort: "high" })
  expect(asks(drafted)).toBeUndefined()
  drafted = set("claude", drafted, { model: "fable" })
  expect(asks(drafted)).toBe("claude fable")
  const chosen = { model: "fable", effort: "high" }
  expect(on("claude", drafted).options).toEqual(chosen)
  expect(on("work", drafted).options).toEqual(chosen)
  // Another Harness has none of its models.
  expect(on("codex", drafted)).toEqual(OWN.codex)
})

test("one picked where the draft went to goes back with it, as the model it starts on does", () => {
  let drafted = set("claude", { by: {} }, { model: "fable" })
  drafted = set("work", drafted, { effort: "low" })
  expect(asks(drafted)).toBe("claude fable")
  expect(on("claude", drafted).options).toEqual({
    model: "fable",
    effort: "low",
  })
  drafted = set("work", drafted, { model: "opus" })
  expect(asks(drafted)).toBe("work opus")
  expect(on("claude", drafted).options).toEqual({
    model: "opus",
    effort: "low",
  })
})

test("an account has the model picked by its own word, or keeps its own, as its composer shows", () => {
  let drafted = set("claude", { by: {} }, { model: "haiku", effort: "low" })
  expect(on("team", drafted).options).toEqual({
    model: "claude-haiku",
    effort: "low",
  })
  drafted = set("claude", drafted, { model: "fable" })
  expect(on("team", drafted).options).toEqual({ model: "opus", effort: "low" })
  // With no model of its own said, it says none.
  drafted = set("claude", drafted, { model: "haiku" })
  expect(on("work", drafted).options).toEqual({ effort: "low" })
})

test("a default goes along where it says which model it is, and stays picked on its own account", () => {
  const offer = (says: string) => {
    const options = models("default", "opus=Opus 5.5")
    options[0]!.choices[0]!.description = says
    return options
  }
  const runs = (says: string) => {
    const options = offer(says)
    const was = { ...DEFAULT_SETTINGS, options: { model: "opus" } }
    const next = { ...was, options: { model: "default" } }
    const drafted = choseOn(
      "claude",
      { by: {} },
      was,
      next,
      { options },
      LISTED
    )
    return ["claude", "work"].map(
      (id) => draftedOn(id, drafted, was, offers(options), LISTED).options.model
    )
  }
  expect(runs("Opus 5.5")).toEqual(["default", "default"])
  expect(runs("Sonnet 5.6")).toEqual(["default", "default"])
  expect(runs("claude-sonnet-5-6")).toEqual(["default", "default"])
  expect(runs("Use the default (now 5.6)")).toEqual(["default", "opus"])
})

test("the model an account shows instead of the one picked is a pick too", () => {
  let drafted = set("claude", { by: {} }, { model: "fable" })
  expect(on("team", drafted).options).toEqual({ model: "opus" })
  drafted = set("team", drafted, {}, {}, true)
  expect(asks(drafted)).toBe("team opus")
  expect(on("claude", drafted).options).toEqual({ model: "opus" })
})

test("what an account does not offer of what was chosen is its own", () => {
  const drafted = set("claude", { by: {} }, { effort: "max", fast: true })
  expect(on("work", drafted).options).toEqual({ effort: "medium" })
  expect(on("team", drafted).options).toEqual({ model: "opus" })
  // One that offered nothing yet may offer it.
  const kept = draftedOn("work", drafted, OWN.work!, offers([]), LISTED).options
  expect(kept).toEqual({ effort: "max", fast: true })
})

test("an account keeps its own mode, unless one was chosen in the draft", () => {
  let drafted = set("claude", { by: {} }, { model: "fable" })
  expect(on("claude", drafted).mode).toBe("full_access")
  expect(on("work", drafted).mode).toBe("supervised")
  drafted = set("claude", drafted, {}, { mode: "accept_edits", own_mode: "e" })
  expect(on("work", drafted)).toMatchObject({
    mode: "accept_edits",
    own_mode: "e",
    plan: false,
  })
  expect(on("codex", drafted).mode).toBe("supervised")
  // One it does not have, or a plan where it makes none, is its own too.
  drafted = set("claude", drafted, {}, { plan: true })
  const bare = { options: OPTIONS.work!, plans: false }
  const other = { ...bare, modes: [{ id: "other", name: "Other" }] }
  expect(draftedOn("work", drafted, OWN.work!, other, LISTED)).toMatchObject({
    mode: "supervised",
    plan: false,
  })
  // One that shows another's options and has not run yet may have both: what
  // was chosen to ask more is not lost to its own that asks less.
  drafted = set("work", drafted, {}, { mode: "supervised", own_mode: "ask" })
  const own = OWN.claude!
  expect(draftedOn("claude", drafted, own, bare, LISTED)).toMatchObject({
    mode: "supervised",
    own_mode: "ask",
    plan: true,
  })
})

test("on the fallback of another Harness, a choice that is no model leaves the pick, and a model is the new one", () => {
  let drafted = set("claude", { by: {} }, { model: "fable" })
  drafted = set("codex", drafted, { effort: "high" })
  expect(asks(drafted)).toBe("claude fable")
  expect(on("claude", drafted).options).toEqual({ model: "fable" })
  drafted = set("codex", drafted, { model: "mini" })
  expect(asks(drafted)).toBe("codex mini")
  expect(on("codex", drafted).options).toEqual({
    model: "mini",
    effort: "high",
  })
  // Back on the first, it starts on its own, as the engine asks its room.
  expect(on("claude", drafted)).toEqual(OWN.claude)
})

const ASK = { id: "ask", name: "Ask" }
/** arc's accounts: the second of its Harness alone has every model. */
const ARC = [
  { id: "few", harness: "claude" },
  { id: "ours", harness: "claude" },
  { id: "codex", harness: "codex" },
]
const AT_ARC = {
  few: { options: models("opus"), modes: [ASK], plans: true },
  ours: { options: models("opus", "fable"), modes: [ASK], plans: true },
}
const EVERY = Object.fromEntries(
  Object.entries(AT_ARC).map(([id, offer]) => [
    id,
    { at: 0, settings: DEFAULT_SETTINGS, offer: { ...NO_OFFER, ...offer } },
  ])
)

test("what was chosen goes along to another Project, on the account there that has the model (#5903)", () => {
  let drafted = set("work", { by: {} }, { model: "fable", effort: "high" })
  drafted = set("work", drafted, {}, { mode: "supervised", own_mode: "ask" })
  const gone = wentAway(drafted, false)
  expect(pickedIn(gone, ARC, EVERY)).toEqual({
    harness: "ours",
    model: "fable",
  })
  const own = OWN.claude!
  expect(draftedOn("ours", gone, own, AT_ARC.ours, ARC)).toMatchObject({
    own_mode: "ask",
    options: { model: "fable", effort: "high" },
  })
  // One that offered nothing yet may have it, where no other has.
  const none = { ...EVERY, ours: { ...EVERY.ours!, offer: NO_OFFER } }
  expect(pickedIn(gone, ARC, none)?.harness).toBe("ours")
  expect(pickedIn(gone, ARC, {})?.harness).toBe("few")
  expect(pickedIn(gone, ARC, undefined)).toBeUndefined()
  // One without it shows its own.
  expect(draftedOn("few", gone, OWN.team!, AT_ARC.few, ARC).options.model).toBe(
    "opus"
  )
  // From there on to a third, all of it is there still.
  expect(wentAway(gone, false)).toEqual(gone)
  expect(wentAway(drafted, true).picked).toEqual(drafted.picked)
})

test("a mode is never less strict where it went: it goes along, or the nearest no freer one does (#5903)", () => {
  const SHIELDED: OwnMode[] = [
    { id: "default", name: "Manual", shield: "asks" },
    { id: "acceptEdits", name: "Accept edits", shield: "edits" },
    { id: "bypass", name: "Bypass", shield: "full" },
  ]
  const claude = { options: [], modes: SHIELDED, plans: true }
  const free: Settings = { ...DEFAULT_SETTINGS, mode: "full_access" }
  const pick = (own_mode: string, mode: Mode, modes = SHIELDED) =>
    choseOn(
      "claude",
      { by: {} },
      free,
      { ...free, mode, own_mode },
      { ...claude, modes },
      LISTED
    )
  const on = (gone: Drafted, id: string, modes: OwnMode[], plans = true) =>
    draftedOn(id, gone, free, { options: [], modes, plans }, ARC)

  // Another Harness, by the shield of its own modes.
  const codex: OwnMode[] = [
    { id: "read-only", name: "Read only", shield: "asks" },
    { id: "full", name: "Full", shield: "full" },
  ]
  const edits = wentAway(pick("acceptEdits", "accept_edits"), false)
  expect(on(edits, "codex", codex)).toMatchObject({
    mode: "supervised",
    own_mode: "read-only",
  })
  // One with no modes, or none Banda knows, runs by Banda's word.
  for (const modes of [[], [{ id: "yolo", name: "Yolo" }]])
    expect(on(edits, "codex", modes)).toMatchObject({
      mode: "accept_edits",
      own_mode: undefined,
    })
  // Its own Harness has it, or has the nearest.
  expect(on(edits, "ours", SHIELDED).own_mode).toBe("acceptEdits")
  const two = SHIELDED.filter((one) => one.id !== "acceptEdits")
  expect(on(edits, "ours", two).own_mode).toBe("default")
  expect(on(wentAway(edits, true), "ours", two).own_mode).toBe("default")
  // One Banda does not know asks, where it is not there.
  const mine = pick("mine", "full_access", [{ id: "mine", name: "Mine" }])
  expect(on(wentAway(mine, false), "codex", codex).own_mode).toBe("read-only")
  expect(on(wentAway(mine, true), "ours", SHIELDED).own_mode).toBe("default")

  // Before its modes are read, it says no freer one beside.
  expect(on(wentAway(mine, false), "ours", [])).toMatchObject({
    mode: "supervised",
    own_mode: "mine",
  })

  // Banda's mode picked there lets it go, and is the one that holds.
  const unread = on(edits, "ours", [])
  const asks = choseOn(
    "ours",
    edits,
    unread,
    { ...unread, mode: "supervised" },
    { options: [] },
    ARC
  )
  expect(on(asks, "ours", [])).toMatchObject({
    mode: "supervised",
    own_mode: undefined,
  })

  // Nor is it freer while the account's Harness is not known.
  const here = pick("acceptEdits", "accept_edits")
  expect(
    draftedOn("work", here, free, { options: [], modes: [], plans: true }, [])
  ).toMatchObject({ mode: "accept_edits" })

  // Another choice there leaves it; another mode there is the new one.
  const offer = { options: [], modes: codex, plans: true }
  const now = on(edits, "codex", codex)
  const planned = choseOn(
    "codex",
    edits,
    now,
    { ...now, plan: true },
    offer,
    ARC
  )
  expect(on(planned, "codex", codex).own_mode).toBe("read-only")
  const freed = choseOn(
    "codex",
    edits,
    now,
    { ...now, mode: "full_access", own_mode: "full" },
    offer,
    ARC
  )
  expect(on(freed, "codex", codex).own_mode).toBe("full")
  // Full access gives way to what its account there starts with.
  expect(
    draftedOn(
      "codex",
      wentAway(pick("bypass", "full_access"), false),
      DEFAULT_SETTINGS,
      offer,
      ARC
    ).mode
  ).toBe("supervised")

  // Plan goes along, where plans are made.
  const plans = wentAway(
    choseOn(
      "claude",
      { by: {} },
      free,
      { ...free, plan: true },
      claude,
      LISTED
    ),
    false
  )
  expect(on(plans, "codex", codex).plan).toBe(true)
  expect(on(plans, "codex", codex, false).plan).toBe(false)
  // As it was chosen last, on whichever Harness.
  const at = on(plans, "codex", codex)
  const off = choseOn("codex", plans, at, { ...at, plan: false }, offer, ARC)
  expect(on(off, "ours", SHIELDED).plan).toBe(false)
})

test("full access stays on its machine and in its page; an own mode not known goes along as Supervised (#5903)", () => {
  const offer = {
    options: [],
    modes: [ASK, { id: "bypass", name: "Bypass", shield: "full" as const }],
  }
  const was: Settings = { ...DEFAULT_SETTINGS, mode: "full_access" }
  const pick = (own_mode: string) =>
    choseOn("claude", { by: {} }, was, { ...was, own_mode }, offer, LISTED)
  const full = pick("bypass")
  expect(wentAway(full, true).by.claude!.own_mode).toBe("bypass")
  expect(wentAway(full, false).by.claude).toEqual({ options: {} })
  expect(held(full)).toBe(full)
  expect(held({ ...full, page: "before" }).by.claude).toEqual({ options: {} })
  const asks = wentAway(pick("ask"), false)
  expect(asks.by.claude).toEqual({
    options: {},
    mode: "supervised",
    own_mode: "ask",
  })
  expect(held({ ...wentAway(asks, false), page: "before" }).by).toEqual(asks.by)
})

test("a message waits till the accounts there say who has what was chosen (#5903)", () => {
  const near = set("work", { by: {} }, { model: "fable" })
  const gone = wentAway(near, false)
  const known = { starts: {}, waiting: false }
  expect(isRead(undefined, "loading", undefined, known)).toBe(true)
  expect(isRead(near, "loading", EVERY, known)).toBe(false)
  expect(isRead(near, "ready", undefined, known)).toBe(true)
  expect(isRead(gone, "ready", undefined, known)).toBe(false)
  expect(isRead(gone, "ready", EVERY, { ...known, waiting: true })).toBe(false)
  expect(isRead(gone, "ready", EVERY, known)).toBe(true)
  // Where it starts is not said yet.
  expect(isRead(near, "ready", EVERY, { waiting: true })).toBe(false)
  // None starts there, or its accounts are refused: it goes.
  expect(isRead(gone, "loading", undefined, { waiting: false })).toBe(true)
  expect(isRead(gone, "refused", undefined, known)).toBe(true)
})

test("a default is the model of its name there, on the account that has it (#5903)", () => {
  const picked = {
    harness: "claude",
    of: "claude",
    model: "default",
    option: "model",
    named: "fable",
  }
  const gone = wentAway({ by: {}, picked }, false)
  expect(pickedIn(gone, ARC, EVERY)).toEqual({
    harness: "ours",
    model: "fable",
  })
})
