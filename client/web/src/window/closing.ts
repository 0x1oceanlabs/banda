/**
 * Before a hand closes a Pane in the new window (#2742, row 56; ADR
 * 0188): the one place that says whether the Person is asked first. A
 * close closes at once, but where the Pane's label says what closing it
 * ends (`Label.ends`, as the program a shell runs in a terminal): then
 * the card asks once, under its tab (`next/Asks.tsx`), and the Pane
 * closes on the Person's word. It asks from the label alone and looks
 * into no Pane. Only the hand's closes come here: a tab's ×, a head's
 * ×, the key and the sidebar's row. A Pane that closes itself, an
 * Agent's close and the CLI's are not asked, and the engine refuses
 * nothing for it.
 *
 * It keeps nothing but the question while it stands, one for each
 * Window, as a menu its being open. It is here and not in `next/`,
 * which only the Window's root takes: the keys' list reads it too.
 */
import { Store } from "@banda/core"
import { useSelected } from "@banda/core/react"
import type { Action } from "@banda/ui/module"
import type { Label } from "@banda/ui/pane"
import { saidNow } from "../registry"
import { focused, focusEntry, type Workspaces } from "../tiling/model"

/** The Pane the Person is asked about, and what closes it. */
export type Asked = { entry: string; close: () => void }

/** What closing the Pane of `entry` ends, as it says now; none where it
 * closes at once. */
export function endsOf(
  entry: string,
  said: ReadonlyMap<string, Label | null> = saidNow()
): string | undefined {
  return said.get(entry)?.ends
}

/** One per Window: the question, while it stands. */
export class Closing {
  readonly #asked = new Store<Asked | undefined>(undefined)
  readonly get = this.#asked.get
  readonly subscribe = this.#asked.subscribe

  /** Closes the Pane of `entry` with `close`, or asks first where it
   * says what closing it ends: `show` brings it in front then, where
   * its question stands. */
  readonly by = (entry: string, close: () => void, show: () => void): void => {
    if (endsOf(entry) === undefined) return close()
    show()
    this.#asked.set({ entry, close })
  }

  /** The Person's answer: Close closes the Pane asked about, Keep
   * leaves it. Either way the question goes. */
  readonly answer = (closes: boolean): void => {
    const was = this.#asked.get()
    this.#asked.set(undefined)
    if (closes) was?.close()
  }
}

/** The Pane the Person is asked about now, if any. */
export function useAsked(closing: Closing): Asked | undefined {
  return useSelected(closing.subscribe, closing.get)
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
      on.closing.by(
        entry,
        () => action.run(on, { ...args, entry }),
        () => on.change((workspaces) => focusEntry(workspaces, entry))
      )
    },
  }
}
