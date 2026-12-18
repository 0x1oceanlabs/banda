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
 */
import { Store } from "@banda/core"
import type { Action } from "@banda/ui/module"
import { leads, saidNow } from "../registry"
import { focused, focusEntry, type Workspaces } from "../tiling/model"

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
 * first, as ever. A Task has no ×: it goes to the Archive or Later
 * (row 56). So the key leaves a Task's Agent in focus as its tab does,
 * but one beside another's, whose × takes it out of the card (#4248).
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
      if (typeof named !== "string" && agentIn(on.drawn())) {
        on.uncover()
        return
      }
      const entry = typeof named === "string" ? named : focused(on.drawn())?.id
      if (entry === undefined || endsOf(entry) === undefined)
        return action.run(on, args)
      if (typeof named !== "string" && on.uncover()) return
      on.change((workspaces) => focusEntry(workspaces, entry))
      on.closing.ask(entry, () => action.run(on, { ...args, entry }))
    },
  }
}

/** Whether the Pane in focus is a Task's Agent: a Thread, which leads
 * its Group, and not one beside another's. */
function agentIn(workspaces: Workspaces): boolean {
  const entry = focused(workspaces)
  if (!entry || !leads(entry)) return false
  return !workspaces.beside?.some((one) => one.thread === entry.id)
}
