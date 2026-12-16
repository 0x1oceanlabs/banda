/**
 * What the machines say of the Tasks that call the Person (ADR 0196,
 * decision 3), each until the window's own list has the call it is
 * about: the two come by roads of their own, in either order.
 */
import type { Chime, Said } from "@banda/contract/notifications"
import type { Call } from "@banda/ui/pane"

/** How long a word waits for its call, in ms: past that the call went
 * before the window listed it, and nothing is told. */
export const WAITS = 10_000

type Waiting = Map<string, { chime: Chime; until: number }>

export class Words {
  readonly #tell: Waiting = new Map()
  readonly #calling: Waiting = new Map()

  hear(said: Said): void {
    const [waiting, tells] =
      "tell" in said ? [this.#tell, said.tell] : [this.#calling, said.calling]
    for (const { task, chime } of tells)
      waiting.set(task, { chime, until: Date.now() + WAITS })
  }

  /** The calls of `calling` a machine said to tell of and `news` says
   * are: a word of one told already waits for the Task's next call, which
   * the list is yet to have. `lost` hears each Task whose call never
   * came. */
  take(
    calling: readonly Call[],
    news: (call: Call) => boolean,
    lost: (task: string) => void
  ): Call[] {
    for (const [task, { until }] of this.#tell)
      if (until <= Date.now()) {
        this.#tell.delete(task)
        lost(task)
      }
    return calling.filter(
      (call) =>
        this.#about(this.#tell, call) &&
        news(call) &&
        this.#tell.delete(call.about)
    )
  }

  /** Whether its machine said, as the window came to it, that `call`
   * called already, and so left it to the window. */
  left(call: Call): boolean {
    return this.#about(this.#calling, call)
  }

  #about(waiting: Waiting, call: Call): boolean {
    const word = waiting.get(call.about)
    return (
      call.byEngine === true &&
      word?.chime === call.chime &&
      Date.now() < word.until
    )
  }
}
