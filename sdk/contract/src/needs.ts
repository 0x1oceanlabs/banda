/**
 * What a call needs of an engine older than this window (ADR 0183).
 *
 * - A call the engine refuses as one it does not take, a method or a
 *   parameter, is said in the newer side's words where the engine is
 *   older: which Banda to update (decision 4).
 * - An engine refuses a method it has not, and a parameter it does not
 *   take, `invalid`, never `not_found`, and names it `unknown`, as every
 *   Stable since 0.2705 does: a caller that falls back for an older
 *   engine asks `lacks`, which reads that name, never the words (#3387).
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
import { OLDER } from "./generated/OLDER"
import { PROTOCOL_RANGE } from "./generated/PROTOCOL_RANGE"
import { here } from "./runs"
import { above } from "./version"
import type { EngineFrame } from "./generated/EngineFrame"
import type { Refusal } from "./generated/Refusal"

/** What the engine said of itself in its welcome. */
type Said = Pick<Extract<EngineFrame, { type: "welcome" }>, "named" | "version">

/** This window's version, as the build says it (`BANDA_VERSION`); none
 * in a build by hand, which says no engine is older. Its `hello` says it,
 * so a refusal of its protocol names it (ADR 0183, decision 2). Read
 * when asked, as a client with no page says it as it starts (`runsOn`). */
export const mine = (): string | undefined => here().version()

/** This window's version as a `hello` says it: none in a build by hand. */
export function versionSaid(): { version?: string } {
  const version = mine()
  return version ? { version } : {}
}

/** What this window says first on a connection, all but its token. A
 * parameter a method does not take is refused, never dropped (ADR 0183,
 * decision 9). It reads all along, so its WebSocket answers the engine's
 * pings (P2-4). */
export const hello = () =>
  ({
    type: "hello",
    protocol: PROTOCOL_RANGE.min,
    protocols: PROTOCOL_RANGE,
    ...versionSaid(),
    strict: true,
    pongs: true,
  }) as const

/** Why this window shares no protocol with an engine that speaks the
 * protocols `theirs`, or only the one `protocol` as one from before
 * ranges, and which end to update; none when they share one, as the
 * engine's own pick finds it (ADR 0183, decision 1). */
export function unspoken(theirs: {
  protocol?: number
  protocols?: { min: number; max: number }
  version?: string
}): string | null {
  const { min, max } = theirs.protocols ?? {
    min: theirs.protocol ?? 0,
    max: theirs.protocol ?? 0,
  }
  if (min <= max && min <= PROTOCOL_RANGE.max && max >= PROTOCOL_RANGE.min)
    return null
  const there = `Banda there${theirs.version ? ` (${theirs.version})` : ""}`
  const older = max < PROTOCOL_RANGE.min ? there : "this window's Banda"
  return `the engine there speaks protocols ${min} to ${max}, this window ${PROTOCOL_RANGE.min} to ${PROTOCOL_RANGE.max}: update ${older}`
}

/** Whether `refusal` says its engine has no method `method`: one older
 * than it (ADR 0183, decision 4). It names it as `unknown`, as every
 * Stable since 0.2705 does; its words are never read (P4-3, #3387). */
export function lacks(refusal: Refusal, method: string): boolean {
  return refusal.code === "invalid" && refusal.unknown === method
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

  /** `refusal` of a call of `method` as this window says it: a call an
   * engine older than it does not take says which Banda to update
   * (decision 4). A method this window does not know stays the engine's:
   * no Banda has it. */
  said(refusal: Refusal, method: string, ours = mine()): Refusal {
    const theirs = this.#said?.version
    if (!ours || !theirs || !above(ours, theirs)) return refusal
    const { unknown } = refusal
    if (!unknown) return refusal
    if (unknown === method && !Object.hasOwn(DOES, method)) return refusal
    const where = this.#door ? "that machine" : "this machine"
    const machine = this.#said?.named?.name ?? where
    return {
      code: "invalid",
      unknown,
      message: OLDER.replaceAll("{machine}", machine)
        .replace("{theirs}", theirs)
        .replace("{mine}", `this window's ${ours}`),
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
