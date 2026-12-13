/**
 * Before a hand closes a Pane in the new window (#2742, row 56; ADR
 * 0188): the one place that says whether the Person is asked first. A
 * close closes at once, but where the Pane's label says what closing it
 * ends (`Label.ends`, as the program a shell runs in a terminal): then
 * the card asks once, under its tab (`next/Asks.tsx`), and the Pane
 * closes on the Person's word. It asks from the label alone and looks
 * into no Pane. Only the hand's closes come here, each as the action
 * `pane.close`: a tab's ×, a head's ×, the key and the sidebar's row. A Pane that closes itself, an
 * Agent's close and the CLI's are not asked, and the engine refuses
 * nothing for it.
 *
 * It keeps nothing but the question while it stands, one for each
 * Window, as a menu its being open. It is here and not in `next/`,
 * which only the Window's root takes: the keys' list reads it too.
 *
 * And what a close took comes back by one more action of the new
 * window's own, `pane.reopen` (`REOPEN`): the engine kept it, and the
 * engine brings it back (`workspaces.reopen`).
 */
import { Store } from "@banda/core"
import type { Action } from "@banda/ui/module"
import { saidNow } from "../registry"
import type { Plan } from "../tiling/arrange"
import { focused, focusEntry, type Workspaces } from "../tiling/model"
import { reopening } from "../tiling/opening"

/** The Pane the Person is asked about, and what closes it. */
export type Asked = { entry: string; close: () => void }

/** What closing the Pane of `entry` ends, as it says now; none where it
 * closes at once. */
export const endsOf = (entry: string): string | undefined =>
  saidNow().get(entry)?.ends

/** One per Window: the question, while it stands. */
export class Closing {
  readonly #asked = new Store<Asked | undefined>(undefined)
  readonly get = this.#asked.get
  readonly subscribe = this.#asked.subscribe

  /** Asks about the Pane of `entry`, which `close` closes. */
  readonly ask = (entry: string, close: () => void): void =>
    this.#asked.set({ entry, close })

  /** The Person's answer: Close closes the Pane asked about, Keep
   * leaves it. Either way the question goes. */
  readonly answer = (closes: boolean): void => {
    const was = this.#asked.get()
    this.#asked.set(undefined)
    if (closes) was?.close()
  }
}

/**
 * `pane.close` as the new window runs it. A Pane that says nothing of
 * what its close ends closes as it ever did. One that does, the one
 * named (`entry`, as the sidebar's row names it) or the one in focus,
 * comes in front and is asked about; what lies over the Panes goes
 * first, as ever.
 */
export function asking<
  T extends {
    uncover: () => boolean
    drawn: () => Workspaces
    change: (how: (workspaces: Workspaces) => Workspaces) => void
    closing: Closing
  },
>(action: Action<T>): Action<T> {
  return {
    ...action,
    run: (on, args) => {
      const named = args?.entry
      const entry = typeof named === "string" ? named : focused(on.drawn())?.id
      if (entry === undefined || endsOf(entry) === undefined)
        return action.run(on, args)
      if (typeof named !== "string" && on.uncover()) return
      on.change((workspaces) => focusEntry(workspaces, entry))
      on.closing.ask(entry, () => action.run(on, { ...args, entry }))
    },
  }
}

/**
 * Brings back the Pane the Task in focus closed last (row 56), by the
 * key and by the last line of the side panel's +: one call of the
 * engine's, which kept it. Nothing while there is none to bring. The
 * new window's alone: the one the Person knows stays as it is (ADR
 * 0188, decision 7), so `banda act` has no such action yet, and the
 * call itself is `banda call workspaces.reopen`. A browser Pane keeps
 * the same key for its own tab closed last, while the focus is in it.
 */
export const REOPEN: Action<{
  change: (how: (workspaces: Workspaces) => Plan | undefined) => void
}> = {
  id: "pane.reopen",
  section: "Panes",
  title: "Reopen the Pane closed last",
  keys: [{ code: "KeyT", ctrl: true, shift: true }],
  run: (on) => on.change(reopening),
}
