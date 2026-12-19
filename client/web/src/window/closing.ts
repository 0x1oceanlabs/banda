/**
 * Before a hand closes a Pane in the new window (#2742, row 56; ADR
 * 0188): the one place that says whether the Person is asked first. A
 * close closes at once, but where the Pane's label says what closing it
 * ends (`Label.ends`, as the program a shell runs in a terminal): then
 * the card asks once, under its tab (`window/Asks.tsx`), and the Pane
 * closes on the Person's word. It asks from the label alone and looks
 * into no Pane; a Pane drawn here that has said nothing yet, as a
 * terminal before its screen heard what runs, by what the engine keeps
 * it said (`Named.ends`, #4311). The hand's closes come here, each as
 * the action `pane.close`: a tab's ×, a head's ×, the key and the
 * sidebar's row; and a Task put away with its Group (`pane.put-away`
 * with `group`, #4249), as an archive or a delete asks it. A Pane that closes itself, an
 * Agent's close and the CLI's `workspaces.close` are not asked, and the
 * engine refuses nothing for it.
 *
 * It keeps the questions while they stand, one shown at a time and the
 * others after it, for each Window; and what a Task's put-away closed of
 * its Group, for its Undo to bring back (#4312). It is here and not in
 * `next/`, which only the Window's root takes: the keys' list reads it
 * too.
 */
import { type Readable, Store } from "@banda/core"
import type { ProjectId } from "@banda/contract"
import type { Action } from "@banda/ui/module"
import type { PaneState } from "@banda/ui/pane"
import { drawnHere, GONE_KINDS, leads, saidNow, showsOf } from "../registry"
import {
  type Entry,
  entries,
  find,
  focused,
  focusEntry,
  isShowing,
  runOf,
  showing,
  type Workspaces,
} from "../tiling/model"
import type { Change } from "../tiling/arrange"
import type { KeptNames } from "../tiling/naming"
import { closing, openingHere, pickOf, type Placing } from "../tiling/opening"

/** The Pane the Person is asked about, what closes it, and what brings
 * it in front as its question shows. */
export type Asked = { entry: string; close: () => void; front?: () => void }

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
  if (closing.endsOf(entry) === undefined) close()
  else closing.ask(entry, close, front)
}

/** A Pane a put-away closed of its Task's Group, to come back with it:
 * what it showed, and whether it was the one in front. */
type Back = { project: ProjectId; pane: PaneState; front: boolean }

const NONE: KeptNames = new Map()

/** One per Window: the question, while it stands, and what each Task's
 * last put-away closed of its Group. */
export class Closing {
  readonly #asked = new Store<Asked | undefined>(undefined)
  readonly #after: Asked[] = []
  readonly #back = new Map<string, readonly Back[]>()
  readonly #kept: Pick<Readable<KeptNames>, "get">
  readonly get = this.#asked.get
  readonly subscribe = this.#asked.subscribe

  /** `kept`, what the engine keeps of what this Window's Panes said, as
   * its arrangement has it. */
  constructor(kept: Pick<Readable<KeptNames>, "get"> = { get: () => NONE }) {
    this.#kept = kept
  }

  /** What closing the Pane of `entry` ends, as it says now; where it is
   * drawn here and has said nothing yet, as a terminal just drawn, as
   * the engine keeps it (#4311): a Pane this window does not draw is
   * asked about where it is. None where it closes at once. */
  readonly endsOf = (entry: string): string | undefined => {
    const said = saidNow().get(entry)
    if (said !== undefined) return said?.ends
    return drawnHere(entry) ? this.#kept.get().get(entry)?.ends : undefined
  }

  /** Keeps what the put-away of `item` closed of its Group, in place of
   * what its last one kept. */
  readonly keep = (project: ProjectId, item: string, back: readonly Back[]) =>
    back.length > 0
      ? this.#back.set(keyOf(project, item), back)
      : this.#back.delete(keyOf(project, item))

  /** What the put-away of `item` closed of its Group, once: kept no
   * more. */
  readonly take = (project: ProjectId, item: string): readonly Back[] => {
    const key = keyOf(project, item)
    const back = this.#back.get(key) ?? []
    this.#back.delete(key)
    return back
  }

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
      if (entry === undefined || on.closing.endsOf(entry) === undefined)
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

const keyOf = (project: ProjectId, item: string) => `${project}\n${item}`

/** The Tiling's action as the Window runs it: `pane.put-away` as
 * `puttingAway` says, `pane.pick` as `pickingBack`, the others as they
 * are. */
export const putAwayIn = <T extends PutsAway>(action: Action<T>) =>
  action.id === "pane.put-away"
    ? puttingAway(action)
    : action.id === "pane.pick"
      ? pickingBack(action)
      : action

type PutsAway = {
  here: { get: () => { next?: boolean } }
  drawn: () => Workspaces
  change: (how: Change) => void
  closing: Closing
  placing: () => Placing
}

/**
 * `pane.put-away` as the new window runs it with `group`, as an archive
 * or a delete asks it (#4249; Roma's (a)): it closes the Panes that show
 * the Task, as ever, and the other Panes of the Group it leads with them.
 * One whose label says what its close ends comes in front and is asked
 * about first, as a hand's close is (row 56), one after another: Close
 * closes it; Keep leaves it, drawn as a Pane of no Task. Later and a
 * move to another Project put away its Agent's Pane alone, so its Panes
 * wait for it or follow it; the old window's is as it was. The Window
 * keeps those that close at once, but a terminal's, whose close ended its
 * program, for the archive's Undo to bring back (`pickingBack`).
 */
export function puttingAway<T extends PutsAway>(action: Action<T>): Action<T> {
  return {
    ...action,
    run: (on, args) => {
      const { project, item, group } = args ?? {}
      if (
        group !== true ||
        !on.here.get().next ||
        typeof project !== "string" ||
        typeof item !== "string"
      )
        return action.run(on, args)
      const drawn = on.drawn()
      const thing = { project: project as ProjectId, about: item }
      const rest = groupOf(drawn, thing)
      const front = focused(drawn)
      on.closing.keep(
        thing.project,
        item,
        rest
          .filter(
            ({ id, pane }) =>
              on.closing.endsOf(id) === undefined &&
              !GONE_KINDS.includes(pane.kind)
          )
          .map(({ id, project, pane }) => ({
            project,
            pane,
            front: id === front?.id,
          }))
      )
      action.run(on, args)
      for (const { id } of rest)
        askingFirst(
          on.closing,
          id,
          () => on.change(() => closing(id)),
          inFront(on, id)
        )
    },
  }
}

/**
 * `pane.pick` as the new window runs it with `group`, as an archive's
 * Undo asks it (#4312): it goes to the Task's Agent as ever, and once it
 * is drawn, opens again into its Group the Panes its put-away closed, as
 * the card's + opens one, the one that was in front last, in front. One
 * the Group shows already stays as it is.
 */
export function pickingBack<T extends PutsAway>(action: Action<T>): Action<T> {
  return {
    ...action,
    run: (on, args) => {
      action.run(on, args)
      const picked = pickOf(args)
      const about = picked && showsOf(picked.pane)
      if (args?.group !== true || !on.here.get().next || !about) return
      const { project } = picked
      const lead = showing(on.drawn(), { project, about }, showsOf)
      if (!lead) return
      const back = on.closing.take(project, about)
      // The one that was in front last, in front.
      for (const one of back.toSorted((a, b) => +a.front - +b.front))
        on.change((w) =>
          openingHere(
            w,
            one.project,
            one.pane,
            on.placing(),
            lead.id,
            "group",
            {
              focus: one.front,
            }
          )
        )
    },
  }
}

/** The other Panes of the Groups the Panes showing `thing` lead, each
 * once. */
function groupOf(
  workspaces: Workspaces,
  thing: { project: ProjectId; about: string }
): Entry[] {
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
  })
  return [...new Set(rest)]
}
