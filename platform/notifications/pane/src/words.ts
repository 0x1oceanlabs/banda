/**
 * What the machines say of the Tasks that call the Person (ADR 0196,
 * decision 3), each until the window's own list has the call it is
 * about: the two come by roads of their own, in either order.
 */
import type { Chime, Said } from "@banda/contract/notifications"
import type { Call } from "@banda/ui/pane"

/** How long a word waits for its call, in ms: past that the call went
 * before the window listed it, and nothing is told. Longer than the engine
 * waits to try a refused Project again (`REFUSED_AGAIN`). */
export const WAITS = 10_000

/** Each word by what it is about (`idOf`). */
type Waiting = Map<string, { chime: Chime; until: number }>

/** The call of `task` that `by` names, or its one call, where a machine
 * from before names none. */
const idOf = (task: string, by?: string) =>
  by === undefined ? task : `${task}:${by}`

export class Words {
  readonly #tell: Waiting = new Map()
  readonly #calling: Waiting = new Map()

  hear(said: Said): void {
    const [waiting, tells] =
      "tell" in said ? [this.#tell, said.tell] : [this.#calling, said.calling]
    for (const { task, chime, by } of tells)
      waiting.set(idOf(task, by), { chime, until: Date.now() + WAITS })
  }

  /** The calls of `calling` a machine said to tell of and `news` says
   * are: a word of one told already waits for the Task's next call, which
   * the list is yet to have. `lost` hears each whose call never came. */
  take(
    calling: readonly Call[],
    news: (call: Call) => boolean,
    lost: (id: string) => void
  ): Call[] {
    for (const [id, { until }] of this.#tell)
      if (until <= Date.now()) {
        this.#tell.delete(id)
        lost(id)
      }
    return calling.filter((call) => {
      const id = this.#about(this.#tell, call)
      return id !== undefined && news(call) && this.#tell.delete(id)
    })
  }

  /** Whether its machine said, as the window came to it, that `call`
   * called already, and so left it to the window. */
  left(call: Call): boolean {
    return this.#about(this.#calling, call) !== undefined
  }

  /** The word of `waiting` that is about `call`, by its id. */
  #about(waiting: Waiting, call: Call): string | undefined {
    if (!call.byEngine) return undefined
    return [idOf(call.about, call.by), call.about].find((id) => {
      const word = waiting.get(id)
      return word?.chime === call.chime && Date.now() < word.until
    })
  }
}
