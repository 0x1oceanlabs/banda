/**
 * Before a hand closes a Pane in the new window (#2742, row 56; ADR
 * 0188): the one place that says whether the Person is asked first. A
 * close closes at once, but where the Pane's label says what closing it
 * ends (`Label.ends`, as the program a shell runs in a terminal): then
 * the card asks once, under its tab (`window/Asks.tsx`), and the Pane
 * closes on the Person's word. It asks from the label alone and looks
 * into no Pane. The hand's closes come here, each as the action
 * `pane.close`: a tab's ×, a head's ×, the key and the sidebar's row; and
 * a Task put away with its Group (`pane.put-away` with `group`, #4249),
 * as an archive or a delete asks it. A Pane that closes itself, an
 * Agent's close and the CLI's `workspaces.close` are not asked, and the
 * engine refuses nothing for it.
 *
 * It keeps nothing but the questions while they stand, one shown at a
 * time and the others after it, for each Window. It is here and not in `next/`,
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

/** The Pane the Person is asked about, what closes it, and what brings
 * it in front as its question shows. */
export type Asked = { entry: string; close: () => void; front?: () => void }

/** What closing the Pane of `entry` ends, as it says now; none where it
 * closes at once. */
export const endsOf = (entry: string): string | undefined =>
  saidNow().get(entry)?.ends

/** Closes the Pane of `entry` with `close` at once, or, where it says
 * what its close ends, asks about it first in `closing`: as a Group put
 * away closes its Panes, and as a window of its own closes the Pane it
 * draws, where that Pane says what it ends (#4277). */
export function askingFirst(
  closing: Closing,
  entry: string,
  close: () => void,
  front?: () => void
): void {
  if (endsOf(entry) === undefined) close()
  else closing.ask(entry, close, front)
}

/** One per Window: the question, while it stands. */
export class Closing {
  readonly #asked = new Store<Asked | undefined>(undefined)
  readonly #after: Asked[] = []
  readonly get = this.#asked.get
  readonly subscribe = this.#asked.subscribe

  /** Asks about the Pane of `entry`, which `close` closes, once the
   * question shown, if one is, is answered; `front` brings it in front
   * as it shows. */
  readonly ask = (entry: string, close: () => void, front?: () => void) => {
    const asked = { entry, close, front }
    if (this.#asked.get()) this.#after.push(asked)
    else this.#show(asked)
  }

  /** The Person's answer: Close closes the Pane asked about, Keep
   * leaves it. Either way the question goes, and the next one shows. */
  readonly answer = (closes: boolean): void => {
    const was = this.#asked.get()
    this.#asked.set(undefined)
    if (closes) was?.close()
    const next = this.#after.shift()
    if (next) this.#show(next)
  }

  #show(asked: Asked) {
    asked.front?.()
    this.#asked.set(asked)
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
      on.closing.ask(
        entry,
        () => action.run(on, { ...args, entry }),
        inFront(on, entry)
      )
    },
  }
}

/** What brings the Pane of `entry` in front, as its question shows. */
const inFront =
  (
    on: { change: (how: (w: Workspaces) => Workspaces) => void },
    entry: string
  ) =>
  () =>
    on.change((workspaces) => focusEntry(workspaces, entry))

/** Whether the Pane in focus is a Task's Agent: a Thread, which leads
 * its Group, and not one beside another's. */
function agentIn(workspaces: Workspaces): boolean {
  const entry = focused(workspaces)
  if (!entry || !leads(entry)) return false
  return !workspaces.beside?.some((one) => one.thread === entry.id)
}

/** The Tiling's action as the Window runs it: `pane.put-away` as
 * `puttingAway` says, the others as they are. */
export const putAwayIn = <T extends PutsAway>(action: Action<T>) =>
  action.id === "pane.put-away" ? puttingAway(action) : action

type PutsAway = {
  here: { get: () => { next?: boolean } }
  drawn: () => Workspaces
  change: (how: Change) => void
  closing: Closing
}

/**
 * `pane.put-away` as the new window runs it with `group`, as an archive
 * or a delete asks it (#4249; Roma's (a)): it closes the Panes that show
 * the Task, as ever, and the other Panes of the Group it leads with them.
 * One whose label says what its close ends comes in front and is asked
 * about first, as a hand's close is (row 56), one after another: Close
 * closes it; Keep leaves it, drawn as a Pane of no Task. Later and a
 * move to another Project put away its Agent's Pane alone, so its Panes
 * wait for it or follow it; the old window's is as it was.
 */
export function puttingAway<T extends PutsAway>(action: Action<T>): Action<T> {
  return {
    ...action,
    run: (on, args) => {
      const { project, item, group } = args ?? {}
      const rest =
        group === true &&
        on.here.get().next &&
        typeof project === "string" &&
        typeof item === "string"
          ? groupOf(on.drawn(), { project: project as ProjectId, about: item })
          : []
      action.run(on, args)
      for (const entry of rest)
        askingFirst(
          on.closing,
          entry,
          () => on.change(() => closing(entry)),
          inFront(on, entry)
        )
    },
  }
}

/** The other Panes of the Groups the Panes showing `thing` lead, each
 * once. */
function groupOf(
  workspaces: Workspaces,
  thing: { project: ProjectId; about: string }
): string[] {
  const shown = entries(workspaces).filter(
    (entry) => isShowing(entry, thing, showsOf) && leads(entry)
  )
  const rest = shown.flatMap((lead) => {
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
  return [...new Set(rest)]
}
