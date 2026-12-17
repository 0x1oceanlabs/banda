import type { Code } from "./generated/Code"
import type { Refusal } from "./generated/Refusal"

/** The engine refused the call. Decide by `refusal.code`; show `message`. */
export class Refused extends Error {
  readonly refusal: Refusal
  /** Whether the call did not go then: the engine refused the connection,
   * by its goodbye, or is one the client knows lacks what it needs. */
  readonly unsent: boolean
  constructor(refusal: Refusal, { unsent = false }: { unsent?: boolean } = {}) {
    super(refusal.message)
    this.name = "Refused"
    this.refusal = refusal
    this.unsent = unsent
  }
}

/** What a call, a command sent `once` or a stream heard `once` says when
 * the connection broke before the engine answered. */
export const LOST = "The engine went away before it answered."

/** The connection broke before the engine answered, or the client was
 * closed. */
export class Lost extends Error {
  /** Whether it may have run all the same: an act on its way as the
   * connection broke. Else it was not sent, or it only read. */
  readonly may_have_run: boolean
  constructor({ may_have_run = false }: { may_have_run?: boolean } = {}) {
    super(LOST)
    this.name = "Lost"
    this.may_have_run = may_have_run
  }
}

/**
 * An act refused at once, or given up on its way, as the machine its
 * engine is on is out of reach (ADR 0082, decision 16; ADR 0106, law 4):
 * nothing waits for that machine to send it later. Its message says why,
 * as the machine's pill does: "arc is away".
 */
export class Unreachable extends Error {
  /** The machine, as the client knows it: its key in `hosts.toml`, a
   * Pane's `args.host`. */
  readonly host: string
  /** Its name, as the client shows it. */
  readonly machine: string
  /** Since when it is out of reach, in ms since the epoch, where known. */
  readonly as_of?: number
  /** Whether it may have run there all the same: it was on its way as
   * the machine went. Else it was not sent. */
  readonly may_have_run: boolean
  constructor(
    host: string,
    words: string,
    {
      machine = host,
      as_of,
      may_have_run = false,
    }: { machine?: string; as_of?: number; may_have_run?: boolean } = {}
  ) {
    super(words)
    this.name = "Unreachable"
    this.host = host
    this.machine = machine
    if (as_of !== undefined) this.as_of = as_of
    this.may_have_run = may_have_run
  }

  /** The same, for an act that was on its way. */
  sent(): Unreachable {
    const { host, message, machine, as_of } = this
    return new Unreachable(host, message, {
      machine,
      as_of,
      may_have_run: true,
    })
  }
}

/** Why an act was not done, or may have been: the engine refused it
 * (`Refused`), its machine was out of reach (`Unreachable`), or the
 * connection broke (`Lost`). Each says it in words (`problem()`). */
export type NotDone = Refused | Unreachable | Lost

/**
 * What an act came to (ADR 0106, laws 4 and 5; #1226): done, with its
 * answer; refused, not done; or it may have run, as it was on its way as
 * its machine or the connection went, or the engine says so
 * (`may_have_run`, or a code this build does not know): the caller looks
 * before it asks again. A switch on `outcome` that leaves out the third
 * case does not compile where its result must be whole.
 */
export type Outcome<T> =
  | { outcome: "done"; value: T }
  | { outcome: "refused"; error: NotDone }
  | { outcome: "may_have_run"; error: NotDone }

/** Every code this build knows, and whether what it answers may have been
 * done all the same: the compiler asks it of a code the contract gains. */
const MAY_HAVE_RUN: Readonly<Record<Code, boolean>> = {
  invalid: false,
  not_found: false,
  forbidden: false,
  conflict: false,
  may_have_run: true,
  expired: false,
  app_unavailable: false,
  protocol: false,
  revoked: false,
  busy: false,
  internal: false,
}

/** Whether a call the engine refused with `code` may have been done all the
 * same: the code says so, or is a newer Banda's, which this build does not
 * know (#3588). */
const mayHaveRun = (code: Code): boolean =>
  !Object.hasOwn(MAY_HAVE_RUN, code) || MAY_HAVE_RUN[code]

/** `refusal`, of what went before it came: that may have been done. */
export const perhaps = ({ message }: Refusal): Refusal => ({
  code: "may_have_run",
  message: `${message} What was asked may have been done.`,
})

/** The outcome an act's error says, or none for an error no engine and no
 * link gave, as a bug's, which the caller throws on. */
export function notDone(
  error: unknown
): Exclude<Outcome<never>, { outcome: "done" }> | undefined {
  const went =
    error instanceof Refused
      ? !error.unsent && mayHaveRun(error.refusal.code)
      : error instanceof Unreachable || error instanceof Lost
        ? error.may_have_run
        : undefined
  if (went === undefined) return undefined
  return { outcome: went ? "may_have_run" : "refused", error: error as NotDone }
}

/** What `act` came to, as an `Outcome`, which it never throws: as
 * `outcome(engine.command(...))`, or `engine.commandAt` for its `at`. An
 * error that is no outcome, as a bug's, it throws. */
export async function outcome<T>(act: Promise<T>): Promise<Outcome<T>> {
  try {
    return { outcome: "done", value: await act }
  } catch (error) {
    const not = notDone(error)
    if (not) return not
    throw error
  }
}
