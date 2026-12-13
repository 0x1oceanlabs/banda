/**
 * Before a hand closes a Pane in the new window (#2742, row 56; ADR
 * 0188): the one place that says whether the Person is asked first. A
 * close closes at once, but where the Pane's label says what closing it
 * ends (`Label.ends`, as the program that runs in a terminal): then the
 * card asks once, under its tab (`next/Asks.tsx`), and the Pane closes
 * on the Person's word. It asks from the label alone and looks into no
 * Pane. Only the hand's closes come here: a tab's ×, the key and the
 * sidebar's row. An Agent's close and the CLI's are the engine's, which
 * asks nothing and refuses nothing for it.
 *
 * It keeps nothing but the question while it stands, as a menu its
 * being open. It is here and not in `next/`, which only the Window's
 * root takes: the keys' list reads it too.
 */
import type { Action } from "@banda/ui/module"
import type { Label } from "@banda/ui/pane"
import { useSyncExternalStore } from "react"
import { saidNow } from "../registry"
import { focused, focusEntry, type Workspaces } from "../tiling/model"

/** The Pane the Person is asked about, and what closes it. */
export type Asked = { entry: string; close: () => void }

let asked: Asked | undefined
const hearing = new Set<() => void>()

function tell(next: Asked | undefined): void {
  asked = next
  for (const hear of hearing) hear()
}

/** What closing the Pane of `entry` ends, as it says now; none where it
 * closes at once. */
export function endsOf(
  entry: string,
  said: ReadonlyMap<string, Label | null> = saidNow()
): string | undefined {
  return said.get(entry)?.ends
}

/** Closes the Pane of `entry` with `close`, or asks first where it says
 * what closing it ends. */
export function closeBy(entry: string, close: () => void): void {
  if (endsOf(entry) === undefined) close()
  else tell({ entry, close })
}

/** The Person's answer: Close closes the Pane asked about, Keep leaves
 * it. Either way the question goes. */
export function answer(closes: boolean): void {
  const was = asked
  tell(undefined)
  if (closes) was?.close()
}

const hear = (heard: () => void) => {
  hearing.add(heard)
  return () => hearing.delete(heard)
}
const now = () => asked

/** The Pane the Person is asked about now, if any. */
export function useAsked(): Asked | undefined {
  return useSyncExternalStore(hear, now, now)
}

/**
 * `pane.close` as the new window runs it: the Pane it would close, the
 * one named (`entry`, as the sidebar's row names it) or the one in
 * focus, is closed through `closeBy`. What lies over the Panes goes
 * first, as ever. A Pane asked about comes in front, where its question
 * stands.
 */
export function asking<
  T extends {
    uncover: () => boolean
    drawn: () => Workspaces
    change: (how: (workspaces: Workspaces) => Workspaces) => void
  },
>(action: Action<T>): Action<T> {
  return {
    ...action,
    run: (on, args) => {
      const named = args?.entry
      if (typeof named !== "string" && on.uncover()) return
      const entry = typeof named === "string" ? named : focused(on.drawn())?.id
      if (entry === undefined) return
      if (endsOf(entry) !== undefined)
        on.change((workspaces) => focusEntry(workspaces, entry))
      closeBy(entry, () => action.run(on, { ...args, entry }))
    },
  }
}
