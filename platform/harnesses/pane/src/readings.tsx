/** A Sheet still observes each machine on that machine's log. Only the
 * all-machines view namespaces the local Account IDs and asks for keys. */
import type { Engine } from "@banda/contract"
import type { AccountList, Limits, LimitsNow } from "@banda/contract/harnesses"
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
import { type Reading, harnessOf, onceOf } from "./limits"
import {
  type Counted,
  type Period,
  accountsOf,
  counterFor,
  entriesOf,
} from "./usage"

export type LimitsReading = {
  list: AccountList | undefined
  limits: Live<LimitsNow>
}

type JournalReading = {
  journal: Live<Counted>
  period: Period
  split: boolean
}

function Reader({
  engine,
  period,
  now,
  across,
  onLimits,
  onJournal,
}: {
  engine: Engine
  period: Period
  now: number
  across: boolean
  onLimits: (engine: Engine, reading: LimitsReading) => void
  onJournal: (engine: Engine, reading: JournalReading) => void
}) {
  const list = useAccounts(engine)
  const limits = useLimitsLive(engine, now)
  useEffect(() => {
    void engine.call("harnesses.limits", { read: true }).catch(() => undefined)
  }, [engine])
  useEffect(() => {
    onLimits(engine, { list, limits })
  }, [onLimits, engine, list, limits])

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
  const source = useMemo<Source<Counted>>(
    () => ({
      read: () => count(period, until.current),
      filter: {
        module: "harnesses",
        kinds: ["account_changed", "list_changed", "usage_changed"],
      },
      apply: () => READ_AGAIN,
    }),
    [count, period]
  )
  const journal = useMachineLive(engine, source, now)
  useEffect(() => {
    if (journal.state !== "loading")
      onJournal(engine, { journal, period, split: across })
  }, [onJournal, engine, journal, period, across])
  return null
}

export type Seen<T> = { machine: Machine; reading?: T }

function readingsOf<T>(
  machines: Machine[],
  byEngine: Map<Engine, T>
): Seen<T>[] {
  return machines.map((machine) => ({
    machine,
    reading: byEngine.get(machine.engine),
  }))
}

function unavailable<T>(machine: Machine, live?: Live<T>) {
  if (machine.away) return machine.name + " is away"
  if (live?.state === "refused")
    return machine.name + " · " + live.refusal.message
}

/** What a machine reads, each account with the share it warns at. */
type Readings = Omit<LimitsNow, "limits"> & { limits: Reading[] }

function warned(live: Live<LimitsNow> | undefined): Live<Readings> {
  if (live?.state !== "ready") return live ?? { state: "loading" }
  const { view } = live
  const limits = view.limits.map((l) => ({ ...l, warn: view.warn }))
  return { ...live, view: { ...view, limits } }
}

/** The entries that are one login on their machine: what each spent is
 * one account's. By the entry whose limits they are. */
function sameOf(limits: readonly Limits[]): Map<string, string[]> {
  return new Map(limits.map((l) => [l.harness, [l.harness, ...(l.also ?? [])]]))
}

/** Never combine the same local ID across machines. One login on several
 * is one line, and `same` keeps the entries it stands for. A machine that
 * is away counts by the reading it still has here, if any. */
export function limitsAcross(seen: Seen<LimitsReading>[]) {
  const list: AccountList = { at: 0, accounts: [], harnesses: [] }
  const missing: string[] = []
  const origins = new Map<string, string[]>()
  const hidden = new Set<string>()
  const same = new Map<string, string[]>()
  let first: Readings | undefined
  const byMachine = seen.map(({ machine, reading }) => {
    const why = unavailable(machine, reading?.limits)
    if (why) missing.push(why)
    const read = warned(reading?.limits)
    if (!reading || read.state !== "ready") return []
    const { view } = read
    first ??= view
    const id = (local: string) => idOn(machine, local)
    for (const entry of reading.list?.accounts ?? []) {
      const key = id(entry.id)
      list.accounts.push({ ...entry, id: key })
      origins.set(key, [machine.name])
    }
    list.harnesses.push(...(reading.list?.harnesses ?? []))
    const limits = view.limits.map((l) => {
      const key = id(l.harness)
      origins.set(key, [machine.name])
      return { ...l, kind: harnessOf(l), harness: key, also: l.also?.map(id) }
    })
    for (const [key, ids] of sameOf(limits)) same.set(key, ids)
    return limits
  })
  const limits = onceOf(byMachine, {
    away: seen.map(({ machine }) => machine.away),
    shared: (owner, copy) => {
      hidden.add(copy.harness)
      for (const alias of copy.also ?? []) hidden.add(alias)
      origins.get(owner.harness)!.push(...origins.get(copy.harness)!)
      same.get(owner.harness)!.push(...same.get(copy.harness)!)
    },
  }).flat()
  list.accounts = list.accounts.filter((a) => !hidden.has(a.id))
  const live: Live<Readings> = first
    ? { state: "ready", view: { ...first, limits } }
    : { state: "loading" }
  return { list, live, origins, same, missing }
}

// A journal can change hands on one machine. Never apply the latest
// account chips to a total that used another set of journal sources.
function sourcesOf(seen: Seen<JournalReading>[]) {
  return seen.flatMap(({ machine, reading }) => {
    const journal = reading?.journal
    if (machine.away || journal?.state !== "ready" || !journal.view.reading)
      return []
    return journal.view.reads.map((r) => idOn(machine, r.harness))
  })
}

function useCombined(
  seen: Seen<JournalReading>[],
  others: readonly WidgetMachine[],
  period: Period,
  now: number
) {
  const here = seen[0]!.machine
  // A tick refreshes the same view. Another period starts a new view even
  // when no machine changed.
  const view = useMemo(() => ({ here, period }), [here, period])
  const [last, set] = useState<{
    view: typeof view
    others: readonly WidgetMachine[]
    sources: string[]
    answer: Awaited<ReturnType<typeof combine>>
  }>()
  useEffect(() => {
    if (seen.length < 2) return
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
      if (!stopped) set({ view, others, sources: sourcesOf(seen), answer })
    })
    return () => {
      stopped = true
    }
  }, [seen, view, others, period, now])
  // The Window keeps the same sessions while picking a single machine.
  // Show the last complete count on return while the new read runs,
  // only within this minute and for exactly the same live machines.
  if (
    last?.view.period !== period ||
    last.others !== others ||
    !sameOrder(last.sources, sourcesOf(seen))
  )
    return
  if (
    last.view !== view &&
    (last.view.here.engine !== here.engine ||
      last.view.here.away !== here.away ||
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
  period: Period,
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
  const [meters, setMeters] = useState(new Map<Engine, LimitsReading>())
  const onLimits = useCallback(
    (engine: Engine, { list, limits }: LimitsReading) => {
      setMeters((was) => {
        const shown =
          limits.state === "loading" ? was.get(engine)?.limits : limits
        return new Map(was).set(engine, { list, limits: shown ?? limits })
      })
    },
    []
  )
  // A limits update must not ask for all the shared records again.
  // Keep the journal inputs stable until a journal answers or refuses.
  const [journals, setJournals] = useState(new Map<Engine, JournalReading>())
  const onJournal = useCallback((engine: Engine, reading: JournalReading) => {
    setJournals((was) => new Map(was).set(engine, reading))
  }, [])
  const seen = useMemo(() => readingsOf(targets, journals), [targets, journals])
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
          onLimits={onLimits}
          onJournal={onJournal}
        />
      )
  )
  const own = meters.get(engine)
  const limits = useMemo(
    () =>
      across
        ? limitsAcross(
            readingsOf(targets, meters).map((one) =>
              one.machine.away ? { machine: one.machine } : one
            )
          )
        : {
            live: warned(own?.limits),
            list: own?.list,
            same: sameOf(
              own?.limits.state === "ready" ? own.limits.view.limits : []
            ),
            origins: undefined,
            missing: [],
          },
    [across, targets, meters, own]
  )
  const one = journals.get(engine)
  const usage: Live<Counted> = !across
    ? ((one?.period === period ? one?.journal : undefined) ?? {
        state: "loading",
      })
    : joined?.usage
      ? { state: "ready", view: joined.usage }
      : { state: "loading" }
  const view = usage.state === "ready" ? usage.view : undefined
  const { homes, accounts } = useMemo(() => {
    const named = view && entriesOf(view)
    /** The machine each entry the page names is on. */
    const homes = new Map<string, Machine>()
    const accounts = seen.flatMap(({ machine, reading }) => {
      const journal = reading?.journal
      if (journal?.state !== "ready") return []
      const { list } = meters.get(machine.engine) ?? {}
      return accountsOf(list, entriesOf(journal.view))
        .map((a) => ({ ...a, id: across ? idOn(machine, a.id) : a.id }))
        .filter((a) => named?.has(a.id))
        .map((a) => {
          homes.set(a.id, machine)
          return a
        })
    })
    return { homes, accounts }
  }, [view, seen, meters, across])
  return {
    observers,
    limits,
    usage,
    accounts,
    homes,
    away: !across && away,
    missing:
      !across && away && !on?.host && on
        ? [targets[0]!.name + " is away"]
        : [...new Set([...(joined?.missing ?? []), ...limits.missing])],
  }
}
