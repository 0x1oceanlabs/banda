/**
 * The account a new Thread starts on (ADR 0093, decision 7): the default,
 * or the fallback while the default is out and the fallback has room, as
 * its machine's engine says (ADR 0167, decision 5). A Thread the Person
 * put on an account themselves starts there; this is for one they did not.
 */
import { useEffect, useMemo, useState } from "react"
import { Refused, type Engine, type Params } from "@banda/contract"
import { AGENTS_FILE } from "@banda/contract/agents"
import type {
  AccountStop,
  HarnessView,
  Limits,
  LimitsNow,
  LimitWindow,
  PickedModel,
  StartsOn,
  StartsOnNow,
} from "@banda/contract/harnesses"
import { clock } from "@banda/core/react"
import { MINUTE } from "../lib/words"
import { READ_AGAIN, useMachineLive, type Source } from "./use-live"
import { useNow } from "./use-now"
import { useMachine } from "./use-status"

export type { StartsOn }

/** The share of a limit window spent now: a window whose reset passed is
 * empty until the next read. */
export function usedOf(window: LimitWindow, now: number): number {
  if (window.resets_at !== undefined && window.resets_at <= now) return 0
  return Math.max(0, Math.min(100, window.used))
}

/** When an account is out, a window of it spent: the last of its spent
 * windows' resets, or none when one says none, and that window's name.
 * Not out: undefined. What a move offers says it (`moves.ts`). */
export function outOf(
  limits: Limits | undefined,
  now: number
): { until?: number; window?: string } | undefined {
  const spent = (limits?.windows ?? []).filter((w) => usedOf(w, now) >= 100)
  if (spent.length === 0) return undefined
  const never = spent.find((w) => w.resets_at === undefined)
  if (never) return { window: never.label }
  const last = spent.reduce((a, b) => (b.resets_at! > a.resets_at! ? b : a))
  return { until: last.resets_at, window: last.label }
}

/** What is said of an account that is stopped itself, "Work's account is
 * on hold", now and once its Task went on, and what its Person can do. */
const STOPS: Partial<
  Record<AccountStop, { is: string; was: string; help: string }>
> = {
  on_hold: {
    is: "is on hold",
    was: "was on hold",
    help: "Waiting does not lift it: settle it with the provider, then try again.",
  },
  // Its Harness names no cause: a debt is only one of them.
  billing: {
    is: "has a billing issue",
    was: "had a billing issue",
    help: "Waiting may not help: check billing with the provider, then try again.",
  },
}

/** The words for `stop`; none where the Harness named none, or a later
 * engine one this window does not know: its limit is out then. */
export const stopWords = (stop: AccountStop | undefined) => stop && STOPS[stop]

/** What Settings → Agents says of where new Threads start now: "Work is
 * out until 14:20: new Threads start on Personal until then." None while
 * the default has room. */
export function startsOnWords(
  starts: StartsOn,
  harnesses: readonly HarnessView[],
  /** The fallback chosen in the settings, with room or not. */
  fallback: string | undefined
): string | undefined {
  if (!starts.out) return undefined
  const name = (id: string) => harnesses.find((h) => h.id === id)?.name ?? id
  const until = starts.out.until
  const stop = starts.out.signed_out ? undefined : stopWords(starts.out.account)
  const out = starts.out.signed_out
    ? `${name(starts.default)} is signed out`
    : stop
      ? `${name(starts.default)}'s account ${stop.is}`
      : `${name(starts.default)} is out${until === undefined ? "" : ` until ${clock(until)}`}`
  if (!starts.fallback)
    return `${out}: new Tasks start on it still${fallback ? ", as no signed-in fallback has room" : ""}.`
  const till = starts.out.signed_out
    ? ` till ${name(starts.default)} signs in again`
    : stop
      ? " for now"
      : until === undefined
        ? ` till ${name(starts.default)} has room`
        : " until then"
  return `${out}: new Tasks start on ${name(starts.id)}${till}.`
}

const NO_LIMITS: Limits[] = []
/** The engine's `[limits] warn` before it has said: its default. */
const WARN = 80

/** Settings, Usage and the bar follow the same limits. The clock also
 * catches changes to reading and to the look, which have no event. */
export function useLimitsLive(engine: Engine, round: number) {
  const source = useMemo<Source<LimitsNow>>(
    () => ({
      read: () => engine.call("harnesses.limits", {}),
      filter: {
        module: "harnesses",
        kinds: ["limits_changed", "list_changed"],
      },
      apply: () => READ_AGAIN,
    }),
    [engine]
  )
  return useMachineLive(engine, source, round)
}

/** The machine's limits as last read, read again as they change, and the
 * minute they hold at: each minute, as a reset passes. */
export function useLimitsNow(engine: Engine): {
  limits: readonly Limits[]
  /** They are the machine's answer: none before it means nothing. */
  answered: boolean
  now: number
  /** The share spent from which a use warns, in percent: `[limits] warn`. */
  warn: number
} {
  const now = useNow(MINUTE)
  const live = useLimitsLive(engine, now)
  const limits = live.state === "ready" ? live.view.limits : NO_LIMITS
  const warn = live.state === "ready" ? live.view.warn : WARN
  return { limits, answered: live.state === "ready", now, warn }
}

/** How many times a machine has told its `agents.toml`, and the `rev` it
 * told last: none before the first. */
export type AgentsTold = { count: number; rev?: string }

/**
 * What `engine`'s machine has told of its `agents.toml` while `on`: first
 * as it is, on every connection, then each time it reads otherwise, by hand
 * or from Settings. What reads the file on that machine reads it again on
 * each.
 */
export function useAgentsTold(engine: Engine, on: boolean): AgentsTold {
  const [told, setTold] = useState<AgentsTold>({ count: 0 })
  useEffect(() => {
    if (!on) return
    return engine.stream(
      undefined,
      "keys.settings_changed",
      {},
      ({ file, rev }) => {
        if (file === AGENTS_FILE.name)
          setTold(({ count }) => ({ count: count + 1, rev }))
      },
      () => {}
    )
  }, [engine, on])
  return told
}

/** What its machine says to read where a new Thread starts again on: a
 * change of its Accounts, their limits, or a sign-in. */
const STARTS_CHANGE = {
  module: "harnesses",
  kinds: ["list_changed", "limits_changed", "account_changed"],
}

/** Where a new Thread starts now on `engine`'s machine, as that machine's
 * engine says, read again as what it hangs on changes and each minute, as
 * a reset passes. A draft can show the last Account while it waits. A
 * first message sent by its place waits for the current answer. It goes by
 * the model of `agents.toml` or the one `picked` in the draft, and by what
 * the accounts offer: read again as `by`, which says those, is another. */
export function useStartsOn(
  engine: Engine,
  by: string | number,
  { waitForChanges = false, picked }: WhatStarts = {}
) {
  const { harness, model } = picked ?? {}
  const source = useMemo<Source<StartsOnNow>>(
    () => ({
      read: () => askStartsOn(engine, harness, model),
      clearOnRead: waitForChanges,
      filter: STARTS_CHANGE,
      apply: () => READ_AGAIN,
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `by` is what the answer goes by
    [engine, waitForChanges, harness, model, by]
  )
  const live = useMachineLive(engine, source, useNow(MINUTE))
  const machine = useMachine(engine)
  // What this draft was last told stays while it asks for another model.
  const [last, setLast] = useState<{ machine: string; starts?: StartsOn }>()
  if (machine && live.state === "ready") {
    const { starts } = live.view
    if (!picked) said.set(machine, starts)
    if (last?.machine !== machine || last.starts !== starts)
      setLast({ machine, starts })
  }
  const kept = machine && last?.machine === machine ? last : undefined
  return {
    starts: kept ? kept.starts : machine ? said.get(machine) : undefined,
    waiting: live.state === "loading",
    refusal: live.state === "refused" ? live.refusal.message : undefined,
  }
}

/** What a draft asks with: whether it waits for each new answer, and the
 * model its Person picked. */
type WhatStarts = { waitForChanges?: boolean; picked?: PickedModel }

/** Where a new Thread starts, asked once: with `model`, picked on
 * `harness`, if any. An older engine takes no pick (ADR 0183): it says it by
 * what its accounts start on, as it always did. A gesture asks `once`: it
 * fails with no machine there, and never goes on later by itself. */
export async function askStartsOn(
  engine: Engine,
  harness?: string,
  model?: string,
  once = false
): Promise<StartsOnNow> {
  const asks = (asked: Params<"harnesses.starts_on">) =>
    engine.call("harnesses.starts_on", asked, { once })
  if (harness === undefined || model === undefined) return asks({})
  try {
    return await asks({ picked: { harness, model } })
  } catch (error) {
    if (error instanceof Refused && error.refusal.code === "invalid")
      return asks({})
    throw error
  }
}

/** Where a new Thread starts with nothing picked, as each machine last
 * said, by its name. */
const said = new Map<string, StartsOn | undefined>()
