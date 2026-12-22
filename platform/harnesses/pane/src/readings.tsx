/** A Sheet still observes each machine on that machine's log. Only the
 * all-machines view namespaces the local Account IDs and asks for keys. */
import type { Engine } from "@banda/contract"
import type { AccountList, LimitsNow } from "@banda/contract/harnesses"
import { useMachines } from "@banda/core/react"
import { useAccounts } from "@banda/ui/hooks/use-harnesses"
import {
  READ_AGAIN,
  useMachineLive,
  type Live,
  type Source,
} from "@banda/ui/hooks/use-live"
import { useLimitsLive } from "@banda/ui/hooks/use-starts-on"
import { sameOrder } from "@banda/ui/lib/order"
import { MINUTE } from "@banda/ui/lib/words"
import type { WidgetMachine } from "@banda/ui/module"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import {
  type Journal,
  type Machine,
  combine,
  commonUntil,
  idOn,
  machinesOf,
} from "./across"
import { harnessOf, onceOf } from "./limits"
import { type Counted, type Period, accountsOf, counterFor } from "./usage"

type Reading = {
  list: AccountList | undefined
  limits: Live<LimitsNow>
  journal: Live<Counted>
  period?: Period
  split?: boolean
}

function Reader({
  engine,
  period,
  now,
  across,
  say,
}: {
  engine: Engine
  period?: Period
  now: number
  across: boolean
  say: (engine: Engine, reading: Reading) => void
}) {
  const list = useAccounts(engine)
  const limits = useLimitsLive(engine, now)
  useEffect(() => {
    void engine.call("harnesses.limits", { read: true }).catch(() => undefined)
  }, [engine])

  const count = useMemo(
    () => counterFor((span) => engine.call("harnesses.usage", span), across),
    [engine, across]
  )
  // A tick is another round of the same view. Keep it on screen until
  // all machines have answered for the new, common interval.
  const until = useRef(now)
  useEffect(() => {
    until.current = now
  }, [now])
  const source = useMemo<Source<Counted> | null>(
    () =>
      period
        ? {
            read: () => count(period, until.current),
            filter: {
              module: "harnesses",
              kinds: ["account_changed", "list_changed", "usage_changed"],
            },
            apply: () => READ_AGAIN,
          }
        : null,
    [count, period]
  )
  const journal = useMachineLive(engine, source, now)
  useEffect(() => {
    say(engine, { list, limits, journal, period, split: across })
  }, [say, engine, list, limits, journal, period, across])
  return null
}

type Seen = { machine: Machine; reading?: Reading }

function unavailable<T>(machine: Machine, live?: Live<T>) {
  if (machine.away) return machine.name + " is away"
  if (live?.state === "refused")
    return machine.name + " · " + live.refusal.message
}

/** Never combine the same local ID across machines. Fold duplicate
 * logins only for Limits, retaining each machine's own journal in Cost. */
export function limitsAcross(seen: Seen[]) {
  const list: AccountList = { at: 0, accounts: [], harnesses: [] }
  const missing: string[] = []
  const origins = new Map<string, string[]>()
  const warnings = new Map<string, number>()
  const hidden = new Set<string>()
  let first: LimitsNow | undefined
  const byMachine = seen.map(({ machine, reading }) => {
    const why = unavailable(machine, reading?.limits)
    if (why) missing.push(why)
    if (machine.away || reading?.limits.state !== "ready") return []
    const { view } = reading.limits
    first ??= view
    const id = (local: string) => idOn(machine, local)
    for (const entry of reading.list?.accounts ?? []) {
      const key = id(entry.id)
      list.accounts.push({ ...entry, id: key })
      origins.set(key, [machine.name])
    }
    list.harnesses.push(...(reading.list?.harnesses ?? []))
    return view.limits.map((l) => {
      const key = id(l.harness)
      origins.set(key, [machine.name])
      warnings.set(key, view.warn)
      return { ...l, kind: harnessOf(l), harness: key, also: l.also?.map(id) }
    })
  })
  const limits = onceOf(byMachine, {
    shared: (owner, copy) => {
      hidden.add(copy.harness)
      for (const alias of copy.also ?? []) hidden.add(alias)
      origins.get(owner.harness)!.push(...origins.get(copy.harness)!)
    },
  }).flat()
  list.accounts = list.accounts.filter((a) => !hidden.has(a.id))
  const live: Live<LimitsNow> = first
    ? { state: "ready", view: { ...first, limits } }
    : { state: "loading" }
  return { list, live, origins, warnings, missing }
}

// A journal can change hands on one machine. Never apply the latest
// account chips to a total that used another set of journal sources.
function sourcesOf(seen: Seen[]) {
  return seen.flatMap(({ machine, reading }) => {
    const journal = reading?.journal
    if (machine.away || journal?.state !== "ready" || !journal.view.reading)
      return []
    return journal.view.reads.map((r) => idOn(machine, r.harness))
  })
}

function useCombined(
  seen: Seen[],
  others: readonly WidgetMachine[],
  period: Period | undefined,
  now: number
) {
  const here = seen[0]!.machine
  const [last, set] = useState<{
    period: Period
    here: Machine
    others: readonly WidgetMachine[]
    sources: string[]
    answer: Awaited<ReturnType<typeof combine>>
  }>()
  useEffect(() => {
    if (!period || seen.length < 2) return
    const journals: Journal[] = []
    const missing: string[] = []
    for (const { machine, reading } of seen) {
      const live =
        reading?.split && reading.period === period
          ? reading.journal
          : undefined
      const why = unavailable(machine, live)
      if (why) missing.push(why)
      else if (live?.state === "ready" && live.view.until === now)
        journals.push({ machine, usage: live.view })
      else return
    }
    let stopped = false
    void combine(journals, missing).then((answer) => {
      if (!stopped)
        set({ period, here, others, sources: sourcesOf(seen), answer })
    })
    return () => {
      stopped = true
    }
  }, [seen, here, others, period, now])
  // The Window keeps the same sessions while picking a single machine.
  // Show the last complete count on return while the new read runs,
  // only within this minute and for exactly the same live machines.
  if (
    !period ||
    last?.period !== period ||
    last.others !== others ||
    !sameOrder(last.sources, sourcesOf(seen))
  )
    return
  if (
    last.here !== here &&
    (last.here.engine !== here.engine ||
      last.here.away !== here.away ||
      !last.answer.usage ||
      last.answer.missing.length ||
      Math.abs(now - last.answer.usage.until) >= MINUTE ||
      seen.some(
        ({ reading }) =>
          reading?.period !== period ||
          reading.journal.state !== "ready" ||
          !reading.journal.view.reading
      ))
  )
    return
  return last.answer
}

const NONE: readonly WidgetMachine[] = []
export function useReadings(
  engine: Engine,
  machines: readonly WidgetMachine[] = NONE,
  period: Period | undefined,
  now: number,
  picked?: string
) {
  const across = machines.length > 0
  const directory = useMachines()
  const on = directory?.find((m) =>
    across || !picked ? m.host === undefined : m.machine === picked
  )
  const away = on ? on.state === "away" : !!directory && !!picked && !across
  const targets = useMemo(
    () => machinesOf(engine, machines, away),
    [engine, machines, away]
  )
  const until = useMemo(() => commonUntil(targets, now), [targets, now])
  // Keep the last screen for a machine the Person can still pick while
  // away. Only current targets participate, and only live ones in sums.
  const [book, set] = useState(new Map<Engine, Reading>())
  const say = useCallback((engine: Engine, reading: Reading) => {
    set((was) => {
      const last = was.get(engine)
      if (!last) return new Map(was).set(engine, reading)
      // A new subscription first reports loading. If the machine goes
      // away during that read, keep what was already on screen. A refusal
      // replaces it immediately.
      const limits =
        reading.limits.state === "loading" ? last.limits : reading.limits
      const journal = reading.journal.state === "loading" ? last : reading
      return new Map(was).set(engine, {
        limits,
        list: reading.list,
        journal: journal.journal,
        period: journal.period,
        split: journal.split,
      })
    })
  }, [])
  const seen = useMemo(
    () =>
      targets.map((machine) => ({
        machine,
        reading: book.get(machine.engine),
      })),
    [targets, book]
  )
  const joined = useCombined(seen, machines, period, until)
  const observers = targets.map(
    (machine) =>
      !machine.away && (
        <Reader
          key={machine.key || picked || ""}
          engine={machine.engine}
          period={period}
          now={until}
          across={across}
          say={say}
        />
      )
  )
  const one = book.get(engine)
  const limits = across
    ? limitsAcross(seen)
    : {
        live: one?.limits ?? { state: "loading" as const },
        list: one?.list,
        missing: [],
      }
  const usage: Live<Counted> = !across
    ? ((one?.period === period ? one?.journal : undefined) ?? {
        state: "loading",
      })
    : joined?.usage
      ? { state: "ready", view: joined.usage }
      : { state: "loading" }
  const sources = new Set(
    usage.state === "ready" ? usage.view.reads.map((r) => r.harness) : []
  )
  const plans = new Map<string, string | undefined>()
  const accounts = seen.flatMap(({ machine, reading }, index) => {
    const key = (id: string) => (across ? idOn(machine, id) : id)
    const live = reading?.limits
    if (live?.state === "ready")
      for (const l of live.view.limits)
        for (const id of [l.harness, ...(l.also ?? [])])
          plans.set(key(id), l.plan)
    const journal = reading?.journal
    if (journal?.state !== "ready") return []
    const local = accountsOf(
      reading?.list,
      journal.view.reads.map((r) => r.harness)
    )
    if (!across) return local
    return local
      .filter((a) => sources.has(key(a.id)))
      .map((a) => ({
        ...a,
        id: key(a.id),
        key: "m" + index + a.key,
        machine: machine.name,
      }))
  })
  const offline =
    !across && away && (period ? usage : limits.live).state === "loading"
  return {
    observers,
    limits,
    offline,
    usage,
    accounts,
    plans,
    missing:
      !across && away && !on?.host && on
        ? [targets[0]!.name + " is away"]
        : period
          ? (joined?.missing ?? [])
          : limits.missing,
  }
}
