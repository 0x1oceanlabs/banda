/**
 * What a call needs of an engine older than this window (ADR 0183).
 *
 * - A call the engine refuses as one it does not take, a method or a
 *   parameter, is said in the newer side's words where the engine is
 *   older: which Banda to update (decision 4).
 * - An engine refuses a method it has not, and a parameter it does not
 *   take, `invalid`, never `not_found`: a caller that falls back for an
 *   older engine asks `lacks`, or the `invalid` of that one call (0.2697,
 *   #3267).
 * - The client asks every engine strictly, so a parameter a method does
 *   not take is refused, never dropped; but an engine from before that
 *   drops the parameters it does not read, at a door, where it reads no
 *   session strictly. So before a call `NEEDS` names goes through a door,
 *   the client asks whether that engine has what it needs, and says which
 *   Banda to update when it has not (decision 9). `banda --host` reads
 *   the same table, and says the same words.
 */
import { DOES } from "./generated/does"
import { NEEDS } from "./generated/network/NEEDS"
import { NONE } from "./generated/NONE"
import { OLDER } from "./generated/OLDER"
import { above } from "./version"
import type { EngineFrame } from "./generated/EngineFrame"
import type { Refusal } from "./generated/Refusal"

/** What the engine said of itself in its welcome. */
type Said = Pick<Extract<EngineFrame, { type: "welcome" }>, "named" | "version">

/** This window's version, as the build says it (`BANDA_VERSION`); none
 * in a build by hand, which says no engine is older. */
const MINE = (import.meta as { env?: { BANDA_VERSION?: string } }).env
  ?.BANDA_VERSION

/** Whether `refusal` says its engine has no method `method`: one older
 * than it (ADR 0183, decision 4). It names it as `unknown`, or, from
 * before that, in `none`'s words alone. */
export function lacks(refusal: Refusal, method: string): boolean {
  return (
    refusal.code === "invalid" &&
    (refusal.unknown === method || refusal.message === `${NONE}${method}".`)
  )
}

export class Needs {
  /** What the engine said in its welcome, and whether at a door. */
  #said: Said | undefined
  #door = false
  readonly #ask: (method: string) => Promise<unknown>

  /** `ask` asks the engine a method that takes nothing. */
  constructor(ask: (method: string) => Promise<unknown>) {
    this.#ask = ask
  }

  /** A new session, with what its engine `said`, and whether at a door. */
  welcomed(said: Said, door: boolean): void {
    this.#said = said
    this.#door = door
  }

  /** `refusal` as this window says it: a call an engine older than it
   * does not take says which Banda to update (decision 4). A method this
   * window does not know stays the engine's: no Banda has it. It names
   * what the engine does not take, where its words from before `unknown`
   * did. */
  said(refusal: Refusal, mine = MINE): Refusal {
    const theirs = this.#said?.version
    if (!mine || !theirs || !above(mine, theirs)) return refusal
    const { message } = refusal
    const none = message.startsWith(NONE) && message.endsWith('".')
    const named = none ? message.slice(NONE.length, -2) : undefined
    if (named !== undefined && !Object.hasOwn(DOES, named)) return refusal
    const unknown = refusal.unknown ?? (refusal.code === "invalid" && named)
    if (!unknown) return refusal
    const here = this.#door ? "that machine" : "this machine"
    const machine = this.#said?.named?.name ?? here
    return {
      code: "invalid",
      unknown,
      message: OLDER.replaceAll("{machine}", machine)
        .replace("{theirs}", theirs)
        .replace("{mine}", `this window's ${mine}`),
    }
  }

  /** The refusal a call of `method` with `params` gets before it goes;
   * none when it may go. Asked once the session is open, as its welcome
   * says where it is. */
  async of(method: string, params: unknown): Promise<Refusal | undefined> {
    const said = this.#said
    if (!this.#door || !said || typeof params !== "object" || params === null)
      return
    const given = params as Record<string, unknown>
    const row = NEEDS.find(
      (one) =>
        one.method === method && one.params.some((name) => given[name] != null)
    )
    if (!row) return
    try {
      await this.#ask(row.needs)
      return
    } catch (error) {
      // Only an engine without the method says it has none (ADR 0183,
      // decision 4); a call that never got its answer fails as it is.
      const refusal = (error as { refusal?: Refusal }).refusal
      if (!refusal) throw error
      if (!lacks(refusal, row.needs)) return
    }
    return {
      code: "invalid",
      message: row.words
        .replaceAll("{machine}", said.named?.name ?? "that machine")
        .replaceAll("{version}", said.version ?? "older"),
    }
  }
}
