import { useCallback, useEffect, useMemo, useState } from "react"
import type { Engine } from "@banda/contract"
import type { AccountList, HarnessView, Setup } from "@banda/contract/harnesses"
import { catalog } from "../accounts"

type Setups = Readonly<Record<string, Setup>>
const NONE: Setups = {}

/**
 * The setups of `harnesses` as their machine's engine says them, each
 * followed while it changes (ADR 0140, decision 2); none yet for one whose
 * first answer has not come, and none from an engine that refuses it, as
 * one from before setups does. One asked before and still asked keeps its
 * last answer while the list changes.
 */
export function useSetups(
  engine: Engine,
  harnesses: readonly string[],
  retry = 0
): Setups {
  const key = harnesses.join("\n")
  const [held, setHeld] = useState<{ engine: Engine; all: Setups }>()
  useEffect(() => {
    if (!key) return
    const put = (harness: string, setup: Setup | undefined) =>
      setHeld((now) => {
        const all = { ...(now?.engine === engine ? now.all : NONE) }
        if (setup) all[harness] = setup
        else delete all[harness]
        return { engine, all }
      })
    const stops = key.split("\n").map((harness) =>
      engine.stream(
        undefined,
        "harnesses.setup_watch",
        { harness },
        // An engine from before `ready` says none: as one that refuses.
        // Remove once no machine runs an engine from before it.
        (next) => typeof next.ready === "boolean" && put(harness, next),
        // Ended or refused, it is not said again.
        () => put(harness, undefined)
      )
    )
    return () => stops.forEach((stop) => stop())
  }, [engine, key, retry])
  return useMemo(() => {
    if (held?.engine !== engine || !key) return NONE
    const asked = key.split("\n").filter((harness) => held.all[harness])
    return Object.fromEntries(asked.map((one) => [one, held.all[one]!]))
  }, [held, engine, key])
}

/** One Harness's setup; `undefined` asks nothing. */
export function useSetup(
  engine: Engine,
  harness: string | undefined,
  retry = 0
): Setup | undefined {
  const one = useMemo(() => (harness ? [harness] : []), [harness])
  const all = useSetups(engine, one, retry)
  return harness ? all[harness] : undefined
}

/** An offer has no setup stream until its entry exists. Disabled
 * Accounts stay in Settings. A second enabled profile may already work. */
export type SetupRowOf = {
  account: HarnessView
  setup?: Setup
  note?: string
  checking?: boolean
}

export function connectRows(list: AccountList, all: Setups, open?: string) {
  const rows: SetupRowOf[] = []
  for (const group of catalog(list)) {
    const note = list.setup_notes?.[group.harness]
    if (group.available) {
      rows.push({ account: group.entry, note })
      continue
    }
    const account = group.accounts.find((one) => one.enabled)
    if (!account) continue
    const setup = all[account.id]
    // An unanswered watch is not an offer to add an existing entry.
    if (!setup) rows.push({ account, note, checking: true })
    else if (setup.steps.length) rows.push({ account, setup, note })
  }
  // Engines from before setup have no answers or offers.
  if (rows.every((row) => row.checking)) return []
  if (
    !rows.some((row) => row.account.id === open) &&
    list.accounts.some((one) => one.enabled && all[one.id]?.ready)
  )
    return []
  return rows
}

/**
 * The rows a new Thread shows in place of its phrase (ADR 0140, decision
 * 6): one for each Harness Banda can set up, while no entry on the machine
 * is ready, and while a row's sheet is open, so the one that made its
 * Harness ready can say so. None otherwise. Only the entry the Thread
 * starts on is asked first. If it is not ready or slow to answer,
 * ask the others too. A second account may be the one signed in.
 */
export function useConnect(
  engine: Engine,
  startsOn: string | undefined,
  list: AccountList | undefined
) {
  const [sheet, setSheet] = useState<{ engine: Engine; id: string }>()
  const open = sheet?.engine === engine ? sheet.id : undefined
  const [attempt, setAttempt] = useState<{ engine: Engine; id: string }>()
  const [retry, setRetry] = useState(0)
  const own = useSetup(engine, startsOn, retry)
  const [late, setLate] = useState<{ engine: Engine; id: string }>()
  useEffect(() => {
    if (!startsOn || own) return
    // Give a working default the fast path without holding all other
    // choices behind a CLI that may take minutes to start.
    const timer = setTimeout(() => setLate({ engine, id: startsOn }), 1000)
    return () => clearTimeout(timer)
  }, [engine, startsOn, own])
  const watching =
    open !== undefined ||
    own?.ready === false ||
    (!own && late?.engine === engine && late.id === startsOn)
  const ids = useMemo(
    () =>
      watching
        ? (list?.accounts ?? [])
            .filter((one) => one.enabled && one.id !== startsOn)
            .map((o) => o.id)
        : [],
    [watching, list, startsOn]
  )
  const rest = useSetups(engine, ids, retry)
  // Opening the streams asks the engine to check again. It also recovers
  // a stream that ended or was refused and has no more updates to send.
  const again = useCallback(() => setRetry((n) => n + 1), [])
  useEffect(() => {
    if (!watching) return
    window.addEventListener("focus", again)
    return () => window.removeEventListener("focus", again)
  }, [again, watching])
  if (
    !list ||
    !watching ||
    (attempt?.engine === engine &&
      attempt.id === startsOn &&
      own?.sign_in_unknown)
  )
    return undefined
  const all = startsOn && own ? { ...rest, [startsOn]: own } : rest
  const rows = connectRows(list, all, open)
  if (!rows.length) return undefined
  return {
    rows,
    again,
    onTry: (id: string) => {
      setAttempt({ engine, id })
      setSheet(undefined)
    },
    open: rows.some((row) => row.account.id === open) ? open : undefined,
    onSheet: (id: string, show: boolean) => {
      if (show) setSheet({ engine, id })
      else
        setSheet((now) =>
          now?.engine === engine && now.id === id ? undefined : now
        )
    },
  }
}
