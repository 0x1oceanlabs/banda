/**
 * What a Pane says it shows (`PaneProps.label`) is its own by the engine
 * too, beside its kind and args, so every client calls it the same (ADR
 * 0143, decision 5). The page draws what a Pane says at once, from its
 * own memory (`registry.tsx`); the engine keeps what it says once that
 * has stood for `SETTLED`, so a program that runs for a moment in a
 * terminal writes nothing, and what the engine has already is not sent
 * again. A Pane that says it shows none is forgotten there; one that
 * says nothing here, as one not drawn, changes nothing there. Its
 * `edits` stay the page's: they are no name.
 */
import { type Engine, Unreachable } from "@banda/contract"
import type { Readable } from "@banda/core/react"
import type { Named, Pane } from "@banda/contract/workspaces"
import { saidNow } from "../registry"
import { sameNamed } from "./arrange"

/** How long a Pane's name stands before the engine keeps it, in ms. */
export const SETTLED = 1000

/** How long a name the engine could not be reached for waits before it
 * is sent again, in ms. */
export const AGAIN = 5000

export class Naming {
  readonly #waiting = new Map<string, ReturnType<typeof setTimeout>>()
  /** One more each time it stops: what was on its way before goes no
   * more, and it hears again after, as a dev build mounts it twice. */
  #stops = 0
  readonly #engine: Engine
  readonly #kept: (pane: string) => Pick<Pane, "named"> | undefined

  /** `kept` gives a Pane as the arrangement has it now: none, it holds
   * none such, and its name goes nowhere. */
  constructor(
    engine: Engine,
    kept: (pane: string) => Pick<Pane, "named"> | undefined
  ) {
    this.#engine = engine
    this.#kept = kept
  }

  /** The Pane of `pane` said another thing than it did (`sayLabel`): the
   * engine keeps what it says once that has stood, as it says it then.
   * A title of no words says none, here (`sayLabel`) as there
   * (`kept_name`). One its
   * engine could not be reached for goes again, as it stands then; one
   * the engine refused waits for the Pane to say another thing. */
  readonly said = (pane: string, after = SETTLED): void => {
    clearTimeout(this.#waiting.get(pane))
    const settled = () => {
      this.#waiting.delete(pane)
      const label = saidNow().get(pane)
      const kept = this.#kept(pane)
      // Drawn here no more, it says nothing: the engine keeps its name.
      if (label === undefined || !kept) return
      const named: Named | null = label && {
        title: label.title,
        detail: label.detail,
        ...(label.ends !== undefined && { ends: label.ends }),
      }
      if (sameNamed(kept.named, named ?? undefined)) return
      const stops = this.#stops
      this.#engine
        .command("workspaces.name_pane", { pane, named })
        .catch((error: unknown) => {
          // Again unless it stopped, or the Pane said another thing since.
          if (error instanceof Unreachable) {
            if (stops === this.#stops && !this.#waiting.has(pane))
              this.said(pane, AGAIN)
          } else console.warn("The engine did not keep a Pane's name:", error)
        })
    }
    this.#waiting.set(pane, setTimeout(settled, after))
  }

  /** Stops every name on its way. */
  stop(): void {
    this.#stops += 1
    for (const clock of this.#waiting.values()) clearTimeout(clock)
    this.#waiting.clear()
  }
}

/** The Pane `id` of `kept`, if it holds it. */
export function keptPane(
  kept: readonly { columns: readonly { panes: readonly Pane[] }[] }[],
  id: string
): Pane | undefined {
  for (const workspace of kept)
    for (const column of workspace.columns)
      for (const pane of column.panes) if (pane.id === id) return pane
  return undefined
}

/** What each Pane said it shows, as the engine keeps it, by the Pane's
 * ID: apart from the workspaces drawn, so a name the engine keeps draws
 * no Tile and no widget again (ADR 0088, decision 7). */
export type KeptNames = ReadonlyMap<string, Named>

/** The names `kept` holds; `before` while they are the same, so what
 * reads them draws again only as one changes. */
export function namesOf(
  kept: readonly { columns: readonly { panes: readonly Pane[] }[] }[],
  before: KeptNames
): KeptNames {
  const names = new Map<string, Named>()
  for (const workspace of kept)
    for (const column of workspace.columns)
      for (const pane of column.panes)
        if (pane.named) names.set(pane.id, pane.named)
  const same =
    names.size === before.size &&
    [...names].every(([id, named]) => sameNamed(before.get(id), named))
  return same ? before : names
}

type Arrangement = readonly { columns: readonly { panes: readonly Pane[] }[] }[]

/** The names the engine keeps, read from the arrangement `read` gives as
 * `subscribe` tells it changed; none while it gives none. */
export function keptNames(
  read: () => Arrangement | null,
  subscribe: Readable<unknown>["subscribe"]
): Readable<KeptNames> {
  let from: Arrangement | null = null
  let names: KeptNames = new Map()
  const get = () => {
    const list = read()
    if (list && list !== from) {
      from = list
      names = namesOf(list, names)
    }
    return names
  }
  return { get, subscribe }
}
