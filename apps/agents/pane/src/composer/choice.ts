/**
 * Who a Task writes to and how, in one place (ADR 0114): the account it
 * runs on or starts on, the model and its effort, and what a pick of
 * either does. From what its machine says, its accounts, their limits and
 * the menu of models, and what its session holds, its Harness, settings
 * and offer; the Thread only draws what this answers. The rules are the
 * pure `who.ts`, `how.ts` and `moves.ts`; this joins them to the engine.
 */
import { useMemo, useState } from "react"
import type { Engine } from "@banda/contract"
import type { Offer, Settings } from "@banda/contract/agents"
import { toast } from "@banda/ui/components/sonner"
import { harnessTitle } from "@banda/ui/hooks/use-harnesses"
import { problem } from "@banda/ui/lib/words"
import { useAccounts, useHarnesses } from "../harnesses"
import type { Followed } from "../thread/live-thread"
import { type Move, type Moves, modelsLeft, movesOf } from "../thread/moves"
import { chosen } from "../thread/state"
import { startsOnWords, useLimitsNow, type StartsOn } from "../thread/starts-on"
import { changed, type How, howOf, starred } from "./how"
import type { HowActs } from "./HowPicker"
import { modelName, pickedOf, type Picked } from "./picker"
import { startsWho, type Who, whoOf } from "./who"

export type Choice = {
  /** The Harness the Task's entry is an account of: `claude`. */
  kind: string
  /** What its accounts are grouped under: `Claude Code`. */
  title: string
  /** Its options, split into the picker's and the mode menu's. */
  picked: Picked
  /** A started Task's moves, for the limit's card and the account keys. */
  moves?: Moves
  /** Its "who" (ADR 0114, decision 4): a started Task's moves, or the
   * accounts a new one may start on (ADR 0231, decision 2). */
  who?: Who
  /** Why a new Task starts on the account it does, when that needs
   * saying. */
  why?: string
  /** Hears whether what sets an Agent up shows, which says it then. */
  setConnecting: (show: boolean) => void
  /** Its "how" (decisions 5 to 7), and what a pick there does. */
  how?: How
  howActs?: HowActs
  /** The window of all models, while it is open. */
  allModels: boolean
  closeAllModels: () => void
  /** An account picked in "who": a new Task starts on it. A started one
   * goes to one of its Harness's at once, to another Harness's after the
   * handoff's question, until its first handoff. */
  pickWho: (move: Move) => void
  /** The handoff that asks, above the Message box, and its answers. */
  handoff?: { move: Move; stay: () => void; handOff: () => void }
}

export function useChoice({
  engine,
  thread,
  state,
  harness,
  name,
  settings,
  offer,
  startsOn,
  configure,
  pickAgain,
  moveTo,
  startOn,
}: {
  engine: Engine
  /** None while the Task is not started. */
  thread: string | null
  /** Its turns and items, once started: where it ran, and its handoffs. */
  state?: Pick<Followed, "turns" | "items">
  /** The entry it runs on, or starts on. */
  harness: string
  /** Its entry's name, which "how" says while it has said no models and
   * its machine has not named its Harness. */
  name: string
  settings?: Settings
  offer: Offer
  /** The account a new Task starts on, as its machine says. */
  startsOn?: StartsOn
  configure: (next: Settings) => unknown
  /** As the model shown is picked, which changes no setting; none where
   * that says nothing. */
  pickAgain?: () => unknown
  moveTo: (harness: string) => unknown
  startOn: (harness: string) => unknown
}): Choice {
  const accounts = useAccounts(engine)
  const harnesses = useHarnesses(engine)
  const { limits, now, warn } = useLimitsNow(engine)
  const kind = harnesses.find((one) => one.id === harness)?.harness ?? harness
  const title = harnessTitle(accounts, kind)

  const { picked, how, howActs, allModels, closeAllModels } = useHow({
    engine,
    kind,
    // Its Harness, `Claude Code`, where the machine names it: the account
    // is named beside "how", by its emblem or its own picker.
    name: accounts?.harnesses.find((one) => one.id === kind)?.title ?? name,
    settings,
    offer,
    configure,
    pickAgain,
  })

  // Where a started Task may move, and whether a move to another Harness
  // asks first: until its first handoff (ADR 0078, decision 5).
  const model = picked.model && settings && chosen(settings, picked.model)
  const moves = useMemo((): Moves | undefined => {
    if (thread === null || !state || !harness) return undefined
    const ran = state.turns.flatMap((turn) =>
      turn.harness ? [turn.harness] : []
    )
    const confirm = !state.items.some(
      (item) => item.body.kind === "moved" && item.body.how.kind !== "same"
    )
    const offered = (picked.model?.choices ?? []).map((choice) => ({
      value: choice.value,
      name: modelName(choice),
    }))
    // One no longer offered is known by its word alone.
    const runs =
      typeof model === "string"
        ? (offered.find((one) => one.value === model) ?? {
            value: model,
            name: model,
          })
        : undefined
    return {
      ...movesOf(harnesses, harness, ran, limits, now, runs),
      confirm,
      title,
      models: modelsLeft(offered, harness, runs, limits),
    }
  }, [thread, state, harness, harnesses, limits, now, title, picked, model])
  const [handoff, setHandoff] = useState<Move>()
  // With no Agent ready, its row under the box says what it lacks.
  const [connecting, setConnecting] = useState(false)

  const who = useMemo(
    () =>
      thread === null
        ? startsWho(
            movesOf(harnesses, harness, [], limits, now),
            (of) => harnessTitle(accounts, of),
            accounts,
            limits,
            warn
          )
        : moves && whoOf(moves, accounts, limits, warn),
    [thread, moves, harnesses, harness, limits, now, accounts, warn]
  )
  return {
    kind,
    title,
    picked,
    moves,
    who,
    why:
      !connecting && startsOn?.id === harness
        ? startsOnWords(startsOn, harnesses, accounts?.fallback)
        : undefined,
    setConnecting,
    how,
    howActs,
    allModels,
    closeAllModels,
    pickWho: (move) => {
      if (thread === null) startOn(move.harness.id)
      else if (move.same || !who?.confirm) moveTo(move.harness.id)
      else setHandoff(move)
    },
    handoff: handoff && {
      move: handoff,
      stay: () => setHandoff(undefined),
      handOff: () => {
        setHandoff(undefined)
        moveTo(handoff.harness.id)
      },
    },
  }
}

/** A Harness's "how", wherever it is picked (ADR 0114, decisions 5 to
 * 7): a Task's Message box, and what an account's new Tasks start with.
 * From its options and settings and the menu of models its machine
 * names; a pick goes to `configure` as the settings it makes. */
export function useHow({
  engine,
  kind,
  name,
  settings,
  offer,
  configure,
  pickAgain,
}: {
  engine: Engine
  /** The Harness, whose menu of models it is: `claude`. */
  kind: string
  /** Its name, which "how" says while it has said no models. */
  name: string
  settings?: Settings
  /** What it offers; none while unknown. */
  offer?: Offer
  configure: (next: Settings) => unknown
  pickAgain?: () => unknown
}): Pick<
  Choice,
  "picked" | "how" | "howActs" | "allModels" | "closeAllModels"
> {
  const accounts = useAccounts(engine)
  const options = offer?.options
  const picked = useMemo(() => pickedOf(options ?? []), [options])
  // The menu of models its machine names for its Harness (decision 7).
  const menu = accounts?.harnesses.find((one) => one.id === kind)?.models
  const how = useMemo(
    () => settings && howOf(picked, settings, menu ?? NO_MODELS, name),
    [picked, settings, menu, name]
  )
  const [allModels, setAllModels] = useState(false)
  const set = (
    option: "model" | "effort" | "fast",
    value: string | boolean
  ) => {
    const next = settings && changed(settings, picked[option], value)
    if (next) configure(next)
    else if (option === "model") pickAgain?.()
  }
  const howActs: HowActs | undefined = how && {
    onModel: (value) => set("model", value),
    onLevel: (value) => set("effort", value),
    onFast: (on) => set("fast", on),
    onReset: () => how.reset && configure(how.reset),
    onStar: (value) =>
      void engine
        .command("harnesses.set_models", {
          harness: kind,
          models: starred(how, value),
        })
        // The machine's settings may be another's to change: say its
        // refusal, once however many stars are clicked.
        .catch((error: unknown) =>
          toast.warning(problem(error, "the star"), { id: "star" })
        ),
    onAll: () => setAllModels(true),
  }
  return {
    picked,
    how,
    howActs,
    allModels: allModels && !!how,
    closeAllModels: () => setAllModels(false),
  }
}

const NO_MODELS: readonly string[] = []
