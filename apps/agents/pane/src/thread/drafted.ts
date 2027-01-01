/**
 * What the Person chose for a Task not yet started, and what of it goes
 * along as it goes to another account (#5570), Project or machine (#5903):
 * the model picked says which account has room, so a pick may move the
 * draft. Its Pane's args keep it. What was chosen goes to
 * every account of its Harness, and nothing else: the rest, as the mode, is
 * each account's own. Pure, so plain tests cover it.
 */
import { newId } from "@banda/contract"
import type {
  Defaults,
  HarnessOption,
  Mode,
  Offer,
  OptionChoice,
  OptionValue,
  Settings,
} from "@banda/contract/agents"
import type { HarnessView, PickedModel } from "@banda/contract/harnesses"
import { DEFAULT, modelName, pickedOf } from "../composer/picker"
import { inMode, stricter } from "../settings/ThreadSettings"
import { chosen } from "./state"

/** What was chosen so far. */
export type Drafted = {
  /** The settings chosen but the model, by the Harness of the account they
   * were chosen on. */
  by: Record<string, Partial<Settings>>
  /** The model picked last, the one there is: any other Harness starts on
   * its own, as the engine reads a pick. None while it is the account's. */
  picked?: PickedHere
  /** The mode chosen last in Banda's word, and the Harness it was chosen
   * on. One of an Agent's own that Banda does not know is Supervised. */
  asked?: { mode: Mode; on: string }
  /** Whether Plan was on, as chosen last. */
  planned?: boolean
  /** It went to another Project, where its mode and Plan still hold
   * ({@link asAsked}). */
  went?: true
  /** The page the last choice was made in, and the Agent's own modes picked
   * that are its full access ({@link held}). */
  page?: string
  full?: string[]
}

/** Nothing chosen yet. */
export const NO_PICKS: Drafted = { by: {} }

/** This page, till it is loaded again. */
const PAGE = newId()

/** A model picked, with the option it is of, the Harness of its account and
 * the name its Person read. `harness`, that account, is "" for one of
 * another machine. */
type PickedHere = PickedModel & { option: string; of: string; named?: string }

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
  before: Drafted,
  was: Settings,
  to: Settings,
  { options, modes }: Pick<Offer, "options" | "modes">,
  listed: Listed,
  again = false
): Drafted {
  const { by, picked, full = [] } = before
  // A mode of Banda's picked lets the Agent's own one go, as in the engine.
  const lets = to.mode !== was.mode && to.own_mode === was.own_mode
  const next = lets ? { ...to, own_mode: undefined } : to
  const harness = harnessOf(id, listed)
  const changed = changes(was, next)
  const settings = set(by[harness] ?? {}, changed)
  const mode = modes?.find((one) => one.id === next.own_mode)
  const known = next.own_mode === undefined || mode?.shield !== undefined
  const word: Mode = known ? next.mode : "supervised"
  const chose: Drafted = {
    ...before,
    ...(changed.mode && { asked: { mode: word, on: harness } }),
    ...(changed.plan !== undefined && { planned: changed.plan }),
    by: { ...by, [harness]: settings },
    page: PAGE,
    full:
      mode?.shield === "full" && !full.includes(mode.id)
        ? [...full, mode.id]
        : full,
  }
  const { model } = pickedOf(options)
  if (!model) return { ...chose, picked }
  delete settings.options[model.id]
  const runs = String(chosen(next, model))
  if (!again && runs === chosen(was, model)) return { ...chose, picked }
  const choice = model.choices.find((one) => one.value === runs)
  const named = choice && modelName(choice)
  return {
    ...chose,
    picked: { harness: id, model: runs, option: model.id, of: harness, named },
  }
}

/** `by` with no full access: it is given where this machine's fence holds,
 * or does not (ADR 0083). An own mode Banda does not know stays, as its
 * `mode` is only the one before it. */
const noFull = ({ by, full }: Drafted): Drafted["by"] =>
  Object.fromEntries(
    Object.entries(by).map(([harness, { mode, own_mode, ...rest }]) => {
      if (mode !== "full_access") return [harness, by[harness]!]
      const other = own_mode !== undefined && !full?.includes(own_mode)
      return [harness, { ...rest, ...(other && { own_mode }) }]
    })
  )

/** What a draft's args keep of what was chosen: full access only in the
 * page it was given in, as the fence may be another after a restart. */
export const held = (picks: Drafted = NO_PICKS): Drafted =>
  picks.page === undefined || picks.page === PAGE
    ? picks
    : { ...picks, by: noFull(picks) }

/** `picks` as the draft goes to another Project, on the `same` machine or
 * another, whose accounts have other IDs. Full access stays behind there. */
export const wentAway = (picks: Drafted, same: boolean): Drafted => ({
  ...picks,
  went: true,
  ...(!same && {
    by: noFull(picks),
    picked: picks.picked && { ...picks.picked, harness: "" },
  }),
})

/** The model picked, by an account that is `listed` here: one picked on
 * another machine is of the first that offers it, as `every` says. */
export function pickedIn(
  { picked }: Drafted,
  listed: Listed,
  every: Record<string, Defaults> | undefined
): PickedModel | undefined {
  if (!picked || picked.harness) return picked
  for (const { id, harness } of listed) {
    if (harness !== picked.of) continue
    const { model } = pickedOf(every?.[id]?.offer.options ?? [])
    const word = model && wordOn(id, picked, model.choices)
    if (word !== undefined) return { harness: id, model: word }
  }
  const unread = listed.find(
    ({ id, harness }) =>
      harness === picked.of && every && !every[id]?.offer.options.length
  )
  return unread && { harness: unread.id, model: picked.model }
}

/** Whether an account of `modes` has not the own mode `id`. */
const lacksMode = (modes: Offer["modes"], id: string | undefined): boolean =>
  id !== undefined && !!modes?.length && !modes.some((one) => one.id === id)

/** Whether an account of `modes` makes no plans. */
const lacksPlan = (modes: Offer["modes"], plans: Offer["plans"]): boolean =>
  !!modes?.length && !plans

/** `next`, the settings on `harness` of a draft that went to another Project,
 * never less strict than the mode chosen last: where that one is not there,
 * as on another Harness, it is the nearest no freer one. So goes Plan. */
function asAsked(
  next: Settings,
  harness: string,
  { by, went, asked, planned }: Drafted,
  { modes = [], plans }: Pick<Offer, "modes" | "plans">
): Settings {
  if (!went) return next
  const over = by[harness] ?? {}
  const plan = lacksPlan(modes, plans)
    ? next.plan
    : (planned ?? over.plan ?? next.plan)
  // Full access is where it was chosen alone; elsewhere its own says.
  if (!asked || asked.mode === "full_access") return { ...next, plan }
  const there = !lacksMode(modes, over.own_mode)
  // Its `mode` is ours to say beside one of its own Banda does not know.
  if (asked.on === harness && there) return { ...next, plan, mode: asked.mode }
  const mode = stricter(asked.mode, (there && over.mode) || asked.mode)
  return { ...inMode(next, modes, mode), plan }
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
  drafted: Drafted,
  own: Settings,
  { options, modes, plans }: Pick<Offer, "options" | "modes" | "plans">,
  listed: Listed
): Settings {
  const harness = harnessOf(id, listed)
  const { by, picked } = drafted
  // Of a Harness not known yet, none of its choices is found, as elsewhere.
  const went = drafted.went || !listed.some((one) => one.id === id) || undefined
  const pick = picked?.of === harness ? picked : undefined
  const over = by[harness] ?? {}
  const next = set(own, over)
  const done = () =>
    asAsked(next, harness, { ...drafted, went }, { modes, plans })
  if (options.length === 0) {
    if (pick) next.options[pick.option] = pick.model
    return done()
  }
  // With no modes, it may not have run yet and show another's options alone:
  // one chosen that asks more is not to become its own that asks less.
  if (lacksPlan(modes, plans)) next.plan = own.plan
  if (lacksMode(modes, over.own_mode)) {
    next.mode = own.mode
    next.own_mode = own.own_mode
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
  return done()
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
