/**
 * What is news among what calls, each call once: what its machine says to
 * tell of (`words.ts`; ADR 0196, decision 3), and what no machine says,
 * which the window finds out by itself (decisions 4 and 8). That is
 *
 * - a terminal's call, and a browser's tab that waits for the Person,
 *   which the window alone knows of, and what a Task calls for once such a
 *   tab waits no more;
 * - every call of a machine that does not say, as one of an older build,
 *   or while the window does not hear it;
 * - what called already as the window came to hear its machine, as a Task
 *   that failed while the engine started again.
 *
 * Of those, what a Project's first list holds called before the window
 * looked, as all that a new device finds, and is told of by nobody (#3728).
 */
import type { Said } from "@banda/contract/notifications"
import type { WindowApi } from "@banda/ui/module"
import type { Call, Lists } from "@banda/ui/pane"
import { hostsAway, thingOf } from "@banda/ui/status"
import { eachOf, newsOf } from "./tell"
import { Words } from "./words"

export class News {
  readonly #window: WindowApi
  /** Hears what was done with a call, by its key, and why. */
  readonly #traced: (what: string, key: string) => void
  readonly #words = new Words()
  #calling: readonly Call[] = []
  /** What calls as the lists said last, each Question by itself. */
  get calling(): readonly Call[] {
    return this.#calling
  }
  // What was listed the last time.
  #lists: Lists = {}
  /** The calls, by key, that are news no more while they call so: told
   * of, or never to be; and whether a machine said to tell of each. */
  readonly #settled = new Map<string, boolean>()

  constructor(window: WindowApi, traced: (what: string, key: string) => void) {
    this.#window = window
    this.#traced = traced
  }

  /** What is news as the lists say now, and what stopped calling. */
  listed(): { news: Call[]; gone: Call[] } {
    const before = this.#calling
    this.#calling = eachOf(this.#window.calls.get())
    const { fresh, gone } = newsOf(before, this.#calling)
    // What a tab of the window's that waited called for, till now.
    const tabs = new Set(before.filter((call) => !call.byEngine).map(thingOf))
    for (const { key } of [...gone, ...fresh]) this.#settled.delete(key)
    // The other machines out of reach as they last listed: what they did
    // meanwhile comes in one list as they are heard again, and their cards
    // update silently (ADR 0098, decision 18).
    const away = hostsAway(this.#lists)
    // While Quiet is on, nothing is news, so none is told as it ends
    // either (ADR 0098, decision 21).
    const quiet = this.#window.quiet()
    for (const call of fresh) {
      const never = quiet
        ? "Quiet"
        : this.#ofFirstList(call)
          ? "its Project's first list"
          : call.host !== undefined && away.has(call.host)
            ? `${call.host} was away`
            : undefined
      if (never === undefined) continue
      this.#traced(`not told, ${never}`, call.key)
      this.#settled.set(call.key, false)
    }
    this.#lists = this.#window.items.get()
    const said = this.#said()
    const own = fresh.filter((call) => {
      if (this.#settled.has(call.key)) return false
      const its = !tabs.has(thingOf(call)) && this.#itsMachines(call)
      if (its) this.#traced("its machine says whether to tell of", call.key)
      return !its && this.#settle(call)
    })
    return { news: [...said, ...own], gone }
  }

  /** Whether `call` is of its Project's first list, which is what already
   * was: for a Task the first that holds any, as an App that lists none
   * may come before the Agents'. A machine that says what to tell of knows
   * which is old, also in a Project that comes. */
  #ofFirstList(call: Call): boolean {
    if (this.#itsMachines(call)) return false
    const listed = this.#lists[call.project]
    return call.byEngine ? !listed?.length : listed === undefined
  }

  /** What is news as a machine says `said`. */
  heard(said: Said): Call[] {
    this.#words.hear(said)
    return this.#said()
  }

  /** Whether the Person looks at Banda on another device, which tells
   * them: of `call`, or with none of what a module tells. A machine that
   * says to tell of a call knows where they look. */
  elsewhere(call?: Call): boolean {
    const said = call !== undefined && this.#settled.get(call.key)
    return !said && this.#window.elsewhere()
  }

  /** The calls a machine said to tell of. */
  #said(): Call[] {
    return this.#words.take(
      this.#calling,
      (call) => this.#settle(call, true),
      (id) => this.#traced("a machine's word found no new call of", id)
    )
  }

  /** Whether the machine of `call` says whether to tell of it. One whose
   * thing called by a tab that waits no more it said so of before. */
  #itsMachines(call: Call): boolean {
    return (
      call.byEngine === true &&
      this.#window.telling.decides(call.host) &&
      !this.#words.left(call)
    )
  }

  /** Settles `call`, unless it is. */
  #settle(call: Call, said = false): boolean {
    if (this.#settled.has(call.key)) return false
    this.#settled.set(call.key, said)
    return true
  }
}
