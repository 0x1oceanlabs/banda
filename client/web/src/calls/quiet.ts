/**
 * Quiet (ADR 0098, decision 21; ADR 0099, decision 7): for 30 minutes, an
 * hour, until 9:00 or until turned off, nothing is told: no sound, no
 * toast, no notice on the desktop, and no mark calls. The inbox still
 * fills. It is Banda's own, apart from the desktop's Do Not Disturb.
 *
 * It is the Person's, on every machine of their network (ADR 0181): the
 * engine keeps it in the network's log (`network.quiet` sets it,
 * `network.quieted` says it), so every window and tab hears it change,
 * and a machine pushes nothing while it holds. While it is on,
 * `<html data-quiet>` says so, where the marks read it and hold their
 * calls (banda-mark.tsx). When it ends nothing is played back, and the
 * marks call again on their own next beat.
 */
import type { Engine } from "@banda/contract"
import { sameData } from "@banda/core"
import type { Carried, Quieted, SaidQuiet } from "@banda/contract/network"
import { type Readable, Store, useStore } from "@banda/core/react"
import { HOUR, MINUTE, namedParts, wakes } from "@banda/ui/lib/words"
import { dayAt } from "./later-time"

/** Quiet until a time, in ms; until it is turned off; or off. */
export type Quiet = number | "on" | "off"

/** Whether `quiet` is on at `now`. */
export function quietAt(quiet: Quiet, now: number): boolean {
  return quiet === "on" || (typeof quiet === "number" && quiet > now)
}

/** The next 9:00 after `now`, by the local clock: today's before 9:00,
 * else tomorrow's. */
export function nineAfter(now: number): number {
  const today = dayAt(now, 0, 9, 0)
  return now < today ? today : dayAt(now, 1, 9, 0)
}

/** What the bell offers at `now`, in the prototype's words; "Until
 * tomorrow 9:00" reads "Until 9:00" before 9:00. */
export function choicesAt(now: number): { words: string; quiet: Quiet }[] {
  const nine = nineAfter(now)
  return [
    { words: "30 minutes", quiet: now + 30 * MINUTE },
    { words: "1 hour", quiet: now + HOUR },
    {
      words:
        nine === dayAt(now, 0, 9, 0) ? "Until 9:00" : "Until tomorrow 9:00",
      quiet: nine,
    },
    { words: "Until I turn it off", quiet: "on" },
  ]
}

/** "Quiet", or "Quiet until 18:30" while it is on until a time. */
export function quietWords(quiet: Quiet, now: number): string {
  return typeof quiet === "number" && quiet > now
    ? `Quiet until ${wakes(quiet, now)}`
    : "Quiet"
}

/** Quiet as the engine says it, at `now`: one past its end is off, as
 * `Quiet::holds` has it in the engine (`platform/network/engine/src/log.rs`). */
export function quietOf(said: SaidQuiet | null, now: number): Quiet {
  if (!said) return "off"
  if (said.until === null) return "on"
  return said.until > now && said.until > said.at ? said.until : "off"
}

/** What `network.quiet` takes for `quiet`: none until turned off, and
 * off as a time long past. */
export function untilOf(quiet: Quiet): number | null {
  return quiet === "on" ? null : quiet === "off" ? 0 : quiet
}

/** A piece of the line that says where Quiet holds: words, or a team
 * machine's name, which the bell draws apart. */
export type CarriedPart = string | { name: string }

/**
 * Where the Person's Quiet holds beyond this machine, as one line of
 * words (variant A of the mock, #2867): on the team machines that took
 * it, and for each that did not, why. None where it holds here alone.
 */
export function carriedLine(carried: readonly Carried[]): CarriedPart[] {
  if (carried.length === 0) return []
  const of = (stands: Carried["carry"]["stands"]) =>
    carried
      .filter(({ carry }) => carry.stands === stands)
      .map(({ machine }) => machine)
  const holds = of("holds")
  const line: CarriedPart[] =
    holds.length > 0
      ? ["Quiet here and on ", ...namedParts(holds), "."]
      : ["Quiet here."]
  const clause = (names: string[], one: string, many: string) => {
    if (names.length > 0)
      line.push(" ", ...namedParts(names), names.length > 1 ? many : one)
  }
  clause(
    of("missed"),
    " is away: it goes quiet when it is back.",
    " are away: they go quiet when they are back."
  )
  clause(
    of("later"),
    " keeps its own Quiet, set there later.",
    " keep their own Quiet, set there later."
  )
  for (const { machine, carry } of carried) {
    if (carry.stands !== "refused") continue
    // The other machine's own words, as a sentence of their own.
    const words = carry.words.trim()
    line.push(" ", { name: machine }, " did not take it.")
    if (words) line.push(` ${words}${/[.!?]$/.test(words) ? "" : "."}`)
  }
  return line
}

/** The engine Quiet is the Person's on, as the window reaches it. */
export type QuietEngine = Pick<Engine, "stream" | "command">

/** The page's root, where `data-quiet` says it. The calls part reads no
 * page itself: the root is handed in. */
export type QuietRoot = Pick<Element, "toggleAttribute">

/** The Person's one Quiet, as the engine says it. */
export class Quieting implements Readable<Quiet> {
  readonly #held = new Store<Quiet>("off")
  #engine: QuietEngine | undefined
  /** What the engine said last, and how many turns it has yet to
   * answer: while one is on its way, what the stream says is older. */
  readonly #last = new Store<Quieted>({ quiet: null, here_only: false })
  #turning = 0
  #root: QuietRoot | undefined
  #timer: ReturnType<typeof setTimeout> | undefined

  readonly get = this.#held.get
  readonly subscribe = this.#held.subscribe

  /** What the engine said last: whether it holds on this machine alone,
   * as the network's log had no room for it (ADR 0181, decision 6). */
  readonly said: Readable<Quieted> = this.#last

  /** Whether it is on now. */
  readonly on = (): boolean => quietAt(this.get(), Date.now())

  /** Turns it on until a time, or until turned off, or off: held at once,
   * and said to the engine, whose answer every window hears. Refused, the
   * window holds what the engine said last. */
  readonly turn = (quiet: Quiet): void => {
    this.#take(quiet)
    const engine = this.#engine
    if (!engine) return
    this.#turning++
    engine
      .command("network.quiet", { until: untilOf(quiet) })
      .then(
        (said) => this.#last.set(said),
        (error: unknown) => console.warn("Quiet was not set", error)
      )
      // Only the last turn's answer is taken: one before it is stale.
      .finally(() => --this.#turning === 0 && this.#said(this.#last.get()))
  }

  /** Follows the Person's Quiet on `engine`, and says it on `root`, until
   * the returned stop. */
  follow(root: QuietRoot, engine: QuietEngine): () => void {
    this.#root = root
    this.#engine = engine
    const stop = engine.stream(
      undefined,
      "network.quieted",
      {},
      (said) => {
        this.#last.set(said)
        if (this.#turning === 0) this.#said(said)
      },
      (refusal, error) =>
        console.warn("The Person's Quiet is not heard", refusal ?? error)
    )
    return () => {
      stop()
      clearTimeout(this.#timer)
      this.#root = undefined
      this.#engine = undefined
    }
  }

  #said(said: Quieted) {
    this.#take(quietOf(said.quiet, Date.now()))
  }

  /**
   * Holds `quiet`, says it on the page's root, and ends it on time. While
   * it lasts it looks again each minute: a timer counts no time the
   * machine sleeps, so one asleep past its end turns Quiet off within a
   * minute of waking. It ends by its time on every machine alike, so its
   * end writes nothing.
   */
  #take(quiet: Quiet) {
    clearTimeout(this.#timer)
    this.#timer = undefined
    const now = Date.now()
    const on = quietAt(quiet, now)
    this.#held.set(on ? quiet : "off")
    this.#root?.toggleAttribute("data-quiet", on)
    if (!on || typeof quiet !== "number") return
    this.#timer = setTimeout(
      () => this.#take(Date.now() < quiet ? quiet : "off"),
      Math.min(quiet - now, MINUTE)
    )
  }
}

/** The window's Quiet, the Person's. */
export const quiet = new Quieting()

const same = (value: Quiet) => value
const hereOnly = (said: Quieted) => said.here_only
const NONE: Carried[] = []
const carriedOf = (said: Quieted) => said.carried ?? NONE

/** This window's Quiet, drawn again as it changes. */
export function useQuiet(): Quiet {
  return useStore(quiet, same)
}

/** Whether the Person's Quiet holds on this machine alone. */
export function useQuietHereOnly(): boolean {
  return useStore(quiet.said, hereOnly)
}

/** The team machines the Person's Quiet was carried to, and how it
 * stands at each (#2867). */
export function useQuietCarried(): readonly Carried[] {
  return useStore(quiet.said, carriedOf, sameData)
}
