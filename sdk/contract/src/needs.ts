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
import type { Refusal } from "./generated/Refusal"

/** What the engine said of itself in its welcome. */
interface Said {
  named?: { name: string } | null
  version?: string | null
}

export class Needs {
  /** At a door, what its engine said and whether it has each method
   * asked; none elsewhere. */
  #door: { said: Said; has: Map<string, Promise<boolean>> } | undefined

  readonly #ask: (method: string) => Promise<unknown>

  /** `ask` asks the engine a method that takes nothing. */
  constructor(ask: (method: string) => Promise<unknown>) {
    this.#ask = ask
  }

  /** A new session: at a door, with what its engine `said`. */
  welcomed(said: Said | undefined | false): void {
    this.#door = said ? { said, has: new Map() } : undefined
  }

  /** The refusal a call of `method` with `params` gets before it goes;
   * none when it may go. */
  async of(method: string, params: unknown): Promise<Refusal | undefined> {
    const door = this.#door
    if (!door || typeof params !== "object" || params === null) return
    const given = params as Record<string, unknown>
    const row = NEEDS.find(
      (one) =>
        one.method === method && one.params.some((name) => given[name] != null)
    )
    if (!row) return
    let has = door.has.get(row.needs)
    if (!has) {
      // Only an engine without the method refuses it `invalid`.
      has = this.#ask(row.needs).then(
        () => true,
        (error: { refusal?: Refusal }) => error.refusal?.code !== "invalid"
      )
      door.has.set(row.needs, has)
    }
    if (await has) return
    return {
      code: "invalid",
      message: row.words
        .replaceAll("{machine}", door.said.named?.name ?? "that machine")
        .replaceAll("{version}", door.said.version ?? "older"),
    }
  }
}
