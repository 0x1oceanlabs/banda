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
import type { ProjectId } from "@banda/contract"
import type { Action } from "@banda/ui/module"
import { leads, saidNow, showsOf } from "../registry"
import {
  entries,
  find,
  focused,
  focusEntry,
  isShowing,
  runOf,
  type Workspaces,
} from "../tiling/model"
import type { Change } from "../tiling/arrange"
import { closing } from "../tiling/opening"

/** The Pane the Person is asked about, what closes it, and what follows
 * either answer. */
export type Asked = { entry: string; close: () => void; then?: () => void }

/** What closing the Pane of `entry` ends, as it says now; none where it
 * closes at once. */
export const endsOf = (entry: string): string | undefined =>
  saidNow().get(entry)?.ends

/** One per Window: the question, while it stands. */
export class Closing {
  readonly #asked = new Store<Asked | undefined>(undefined)
  readonly get = this.#asked.get
  readonly subscribe = this.#asked.subscribe

  /** Asks about the Pane of `entry`, which `close` closes; `then`
   * runs after either answer. */
  readonly ask = (entry: string, close: () => void, then?: () => void) =>
    this.#asked.set({ entry, close, then })

  /** The Person's answer: Close closes the Pane asked about, Keep
   * leaves it. Either way the question goes, and what follows it runs. */
  readonly answer = (closes: boolean): void => {
    const was = this.#asked.get()
    this.#asked.set(undefined)
    if (closes) was?.close()
    was?.then?.()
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

/**
 * `pane.put-away` as the new window runs it, the old one's as it was
 * (#4249; Roma's (a)): what
 * puts a Task away, an archive, Later, a delete or a move to another
 * Project, closes the Panes that show it, as ever, and the other Panes
 * of the Group it leads with them. One whose label says what its close
 * ends comes in front and is asked about first, as a hand's close is
 * (row 56): Close closes it, Keep leaves it a loose Pane; several are
 * asked one after another.
 */
export function puttingAway<
  T extends {
    here: { get: () => { next?: boolean } }
    drawn: () => Workspaces
    change: (how: Change) => void
    closing: Closing
  },
>(action: Action<T>): Action<T> {
  return {
    ...action,
    run: (on, args) => {
      if (!on.here.get().next) return action.run(on, args)
      const { project, item } = args ?? {}
      const group =
        typeof project === "string" && typeof item === "string"
          ? groupOf(on.drawn(), { project: project as ProjectId, about: item })
          : []
      action.run(on, args)
      for (const entry of group)
        if (endsOf(entry) === undefined) on.change(() => closing(entry))
      askEach(
        on,
        group.filter((entry) => endsOf(entry) !== undefined)
      )
    },
  }
}

/** The other Panes of the Groups the Panes showing `thing` lead. */
function groupOf(
  workspaces: Workspaces,
  thing: { project: ProjectId; about: string }
): string[] {
  const shown = entries(workspaces).filter(
    (entry) => isShowing(entry, thing, showsOf) && leads(entry)
  )
  return shown.flatMap((lead) => {
    const spot = find(workspaces, lead.id)!
    const { columns } = workspaces.list[spot.workspace]
    if (columns[spot.column].group === undefined) return []
    const { start, end } = runOf(columns, spot.column)
    return columns
      .slice(start, end)
      .flatMap((column) => column.entries)
      .filter((entry) => !shown.includes(entry))
      .map((entry) => entry.id)
  })
}

/** Asks about each Pane of `asked` in turn, in front, as `asking` does. */
function askEach<
  T extends {
    change: (how: Change) => void
    closing: Closing
  },
>(on: T, asked: readonly string[]): void {
  const [entry, ...rest] = asked
  if (entry === undefined) return
  on.change((workspaces) => focusEntry(workspaces, entry))
  on.closing.ask(
    entry,
    () => on.change(() => closing(entry)),
    () => askEach(on, rest)
  )
}
