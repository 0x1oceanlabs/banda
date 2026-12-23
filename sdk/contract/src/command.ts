/** How a command goes to an engine, and what comes back
 * (`Engine.commandAt`). */
import type { Answer, MethodOf } from "./methods"

/**
 * A command's answer, and its place in the log of its scope (ADR 0082,
 * decision 4): the seq of the last fact it wrote, the same as the
 * `Event.seq` a client follows there. A view current at `at` shows what
 * the command did. `null` when it wrote no fact, as when it changed
 * nothing: there is nothing to wait to hear, and a read sent after the
 * answer shows what it did (#880). The fact at `at` is the command's
 * module's own, and a follow whose filter leaves out its kind or its
 * subject does not hear it.
 */
export type Answered<M extends MethodOf<"command">> = {
  answer: Answer<M>
  at: number | null
}

/**
 * How a command goes, beside what it says (`Engine.commandAt`). Each is
 * left out by default, and a caller names only what it needs.
 */
export type CommandOptions = {
  /** A Copy of the command's Project, by its name (ADR 0145): it acts in
   * the Copy's folder. `Engine.in` gives it to every call of a Pane. */
  copy?: string
  /**
   * Sent now, once at most: while the engine is not open it fails at
   * once, and when the connection breaks after it went, it fails then
   * and is not sent again once the engine is back. It fails with `Lost`,
   * or with `Unreachable` for an engine on another machine: while that
   * machine is away, or where the engine names it (`unreachable`), with
   * `may_have_run` once it went. For what must not land later than its caller said it failed,
   * as a Person's mark (ADR 0096, decision 8). One that reached the
   * engine before the break may still run, even after commands sent once
   * the engine is back, so it keeps no place in their order (ADR 0082,
   * decision 4): its fact then says so.
   */
  once?: boolean
  /**
   * The time past which it must not run, in ms since the epoch by this
   * machine's clock, as for a message that waited for its machine (ADR
   * 0105). It goes on the frame as `not_after`, in the host's time: plus
   * how far the host's clock is ahead, as its last `pong` said (`offset`),
   * else as the caller knew it (`ahead`), else as it is. The host refuses
   * it `expired` after, unless it ran: then it answers as it did. An older
   * host ignores it, so the caller drops it in time itself.
   */
  notAfter?: number
  /**
   * How long it may take from now, in ms, in place of `notAfter`: for an
   * act that must not land long after its caller heard it failed. Past it,
   * it is not sent at all. While no `pong` said how far the host's clock is
   * ahead it goes with no time: a clock that is off would refuse one in
   * time.
   */
  within?: number
  /** How far the host's clock is ahead, in ms, as the caller knew it
   * before, for `notAfter` while this engine heard no `pong`: as for a
   * message kept across a restart. Read as the frame goes, so a `pong`
   * heard on the way wins. */
  ahead?: number
}
