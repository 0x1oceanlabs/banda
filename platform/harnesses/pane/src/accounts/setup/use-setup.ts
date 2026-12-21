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
  harnesses: readonly string[]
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
  }, [engine, key])
  return useMemo(() => {
    if (held?.engine !== engine || !key) return NONE
    const asked = key.split("\n").filter((harness) => held.all[harness])
    return Object.fromEntries(asked.map((one) => [one, held.all[one]!]))
  }, [held, engine, key])
}

/** One Harness's setup; `undefined` asks nothing. */
export function useSetup(
  engine: Engine,
  harness: string | undefined
): Setup | undefined {
  const one = useMemo(() => (harness ? [harness] : []), [harness])
  const all = useSetups(engine, one)
  return harness ? all[harness] : undefined
}

/** An offer has no setup stream until its entry exists. Disabled
 * Accounts stay in Settings. A second enabled profile may already work. */
export type SetupRowOf = { account: HarnessView; setup?: Setup; note?: string }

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
    // list_changed can arrive before the first setup of the new entry.
    // Keep its row in place until the sheet can open.
    if (setup?.steps.length || (!setup && account.id === open))
      rows.push({ account, setup, note })
  }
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
 * starts on is asked until that one is found not ready; then every entry
 * that is on, as a second account may be the one signed in.
 */
export function useConnect(
  engine: Engine,
  startsOn: string | undefined,
  list: AccountList | undefined
) {
  const [sheet, setSheet] = useState<{ engine: Engine; id: string }>()
  const open = sheet?.engine === engine ? sheet.id : undefined
  const own = useSetup(engine, startsOn)
  const watching = open !== undefined || own?.ready === false
  const ids = useMemo(
    () =>
      watching
        ? (list?.accounts ?? []).filter((one) => one.enabled).map((o) => o.id)
        : [],
    [watching, list]
  )
  const all = useSetups(engine, ids)
  // What the Person did elsewhere, an install or a sign-in in a terminal,
  // is found when they come back: asked, the engine tells its watchers.
  const again = useCallback(
    () =>
      Promise.all(
        ids.map((harness) => engine.call("harnesses.setup", { harness }))
      ),
    [engine, ids]
  )
  useEffect(() => {
    if (!ids.length) return
    const focus = () => void again().catch(() => {})
    window.addEventListener("focus", focus)
    return () => window.removeEventListener("focus", focus)
  }, [again, ids])
  if (!list || !watching || (!open && ids.some((id) => !all[id])))
    return undefined
  const rows = connectRows(list, all, open)
  if (!rows.length) return undefined
  return {
    rows,
    again,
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
