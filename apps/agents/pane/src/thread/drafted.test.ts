import type { HarnessOption, Settings } from "@banda/contract/agents"
import { expect, test } from "vitest"
import { choseOn, type Drafted, draftedOn } from "./drafted"
import { DEFAULT_SETTINGS } from "./state"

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
  return choseOn(id, drafted, was, next, OPTIONS[id]!, LISTED, again)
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
    const drafted = choseOn("claude", { by: {} }, was, next, options, LISTED)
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
