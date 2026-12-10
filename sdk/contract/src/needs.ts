/**
 * What a call needs of an engine reached at a door (ADR 0183, decision 9).
 * The client asks every engine strictly, so a parameter a method does not
 * take is refused, never dropped; but an engine from before that drops
 * the parameters it does not read, where it reads no session strictly.
 * So before a call `NEEDS` names goes through a door, the client asks
 * whether that engine has what it needs, once a session, and says which
 * Banda to update when it has not. `banda --host` reads the same table.
 */
import { NEEDS } from "./generated/network/NEEDS"
import { NONE } from "./generated/NONE"
import type { EngineFrame } from "./generated/EngineFrame"
import type { Refusal } from "./generated/Refusal"

/** What the engine said of itself in its welcome. */
type Said = Pick<Extract<EngineFrame, { type: "welcome" }>, "named" | "version">

export class Needs {
  /** At a door, what its engine said in its welcome; none elsewhere. */
  #door: Said | undefined
  readonly #ask: (method: string) => Promise<unknown>

  /** `ask` asks the engine a method that takes nothing. */
  constructor(ask: (method: string) => Promise<unknown>) {
    this.#ask = ask
  }

  /** A new session: at a door, with what its engine `said`. */
  welcomed(said: Said | undefined): void {
    this.#door = said
  }

  /** The refusal a call of `method` with `params` gets before it goes;
   * none when it may go. Asked once the session is open, as its welcome
   * says where it is. */
  async of(method: string, params: unknown): Promise<Refusal | undefined> {
    const said = this.#door
    if (!said || typeof params !== "object" || params === null) return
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
      if (refusal.code !== "invalid" || !refusal.message.startsWith(NONE))
        return
    }
    return {
      code: "invalid",
      message: row.words
        .replaceAll("{machine}", said.named?.name ?? "that machine")
        .replaceAll("{version}", said.version ?? "older"),
    }
  }
}
