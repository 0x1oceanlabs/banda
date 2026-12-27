/**
 * What the Person chose for a Task not yet started, and what of it goes
 * along as it goes to another account (#5570): the model picked says which
 * account has room, so a pick may move the draft. What was chosen goes to
 * every account of its Harness, and nothing else: the rest, as the mode, is
 * each account's own. Pure, so plain tests cover it.
 */
import type {
  Defaults,
  HarnessOption,
  Offer,
  OptionChoice,
  OptionValue,
  Settings,
} from "@banda/contract/agents"
import type { HarnessView, PickedModel } from "@banda/contract/harnesses"
import { DEFAULT, modelName, pickedOf } from "../composer/picker"
import { chosen } from "./state"

/** What was chosen so far. */
export type Drafted = {
  /** The settings chosen but the model, by the Harness of the account they
   * were chosen on. */
  by: Record<string, Partial<Settings>>
  /** The model picked last, the one there is: any other Harness starts on
   * its own, as the engine reads a pick. None while it is the account's. */
  picked?: PickedHere
}

/** A model picked, with the option it is of and the name its Person read. */
type PickedHere = PickedModel & { option: string; named?: string }

type Listed = readonly Pick<HarnessView, "id" | "harness">[]

const harnessOf = (id: string, listed: Listed): string =>
  listed.find((of) => of.id === id)?.harness ?? id

/** What `next` sets otherwise than `was`. */
function changes(was: Settings, next: Settings): Partial<Settings> {
  const options = Object.entries(next.options).filter(
    ([id, value]) => value !== was.options[id]
  )
  return {
    ...(next.plan !== was.plan && { plan: next.plan }),
    // The Agent's own mode and its shield are one choice.
    ...((next.mode !== was.mode || next.own_mode !== was.own_mode) && {
      mode: next.mode,
      own_mode: next.own_mode,
    }),
    options: Object.fromEntries(options),
  }
}

/** `settings` with `over` set over them. */
const set = <S extends Partial<Settings>>(
  settings: S,
  over: Partial<Settings>
) => ({
  ...settings,
  ...over,
  options: { ...settings.options, ...over.options },
})

/** `drafted` once its settings on account `id`, which offers `options`,
 * go from `was` to `next`; `again`, the model it showed was picked anew. */
export function choseOn(
  id: string,
  { by, picked }: Drafted,
  was: Settings,
  next: Settings,
  options: HarnessOption[],
  listed: Listed,
  again = false
): Drafted {
  const harness = harnessOf(id, listed)
  const settings = set(by[harness] ?? {}, changes(was, next))
  const after = { ...by, [harness]: settings }
  const { model } = pickedOf(options)
  if (!model) return { by: after, picked }
  delete settings.options[model.id]
  const runs = String(chosen(next, model))
  if (!again && runs === chosen(was, model)) return { by: after, picked }
  const choice = model.choices.find((one) => one.value === runs)
  const named = choice && modelName(choice)
  return {
    by: after,
    picked: { harness: id, model: runs, option: model.id, named },
  }
}

/** The word account `id`, which offers `choices` of models, has for the one
 * `picked` on its Harness: another account may have another for it, and mean
 * another by its default. None where it offers no such model. */
function wordOn(
  id: string,
  picked: PickedHere,
  choices: OptionChoice[]
): string | undefined {
  // A default that does not say what it stands for may be another here, as
  // the engine reads it too (`HarnessOption::model`).
  const says = (one: OptionChoice) =>
    one.value !== DEFAULT ||
    /^\S* ?\d/.test(modelName(one)) ||
    choices.some((other) => other !== one && other.name === modelName(one))
  const named = (one: OptionChoice) =>
    modelName(one) === picked.named && says(one)
  const same = (one: OptionChoice) =>
    one.value === picked.model &&
    (one.value !== DEFAULT || picked.harness === id || named(one))
  return (choices.find(same) ?? choices.find(named))?.value
}

/** What the draft runs with on account `id`, whose own settings are `own`
 * and which offers `offer`: as its composer shows it, so what it does not
 * offer of what was chosen, its model or a mode, is its own. One that
 * offered nothing yet gets it all. */
export function draftedOn(
  id: string,
  { by, picked }: Drafted,
  own: Settings,
  { options, modes, plans }: Pick<Offer, "options" | "modes" | "plans">,
  listed: Listed
): Settings {
  const harness = harnessOf(id, listed)
  const pick =
    picked && harnessOf(picked.harness, listed) === harness ? picked : undefined
  const over = by[harness] ?? {}
  const next = set(own, over)
  if (options.length === 0) {
    if (pick) next.options[pick.option] = pick.model
    return next
  }
  // With no modes, it may not have run yet and show another's options alone:
  // one chosen that asks more is not to become its own that asks less.
  if (modes?.length) {
    if (!plans) next.plan = own.plan
    const mode = over.own_mode
    if (mode !== undefined && !modes.some((one) => one.id === mode)) {
      next.mode = own.mode
      next.own_mode = own.own_mode
    }
  }
  for (const [of, value] of Object.entries(over.options ?? {})) {
    const option = options.find((one) => one.id === of)
    if (option && takes(option, value)) continue
    const its = own.options[of]
    if (its === undefined) delete next.options[of]
    else next.options[of] = its
  }
  const { model } = pickedOf(options)
  const word = pick && model && wordOn(id, pick, model.choices)
  if (word !== undefined) next.options[model!.id] = word
  return next
}

/** Whether `value` is one `option` takes, as the engine says it. */
const takes = ({ choices }: HarnessOption, value: OptionValue): boolean =>
  typeof value === "boolean"
    ? choices.length === 0
    : choices.some((choice) => choice.value === value)

/** The models each account of `every` offers, as one word that is another
 * once they are: where a Task starts goes by them too. */
export const modelsOf = (every: Record<string, Defaults> | undefined) =>
  JSON.stringify(
    Object.entries(every ?? {}).map(([id, { offer }]) => [
      id,
      pickedOf(offer.options).model,
    ])
  )
