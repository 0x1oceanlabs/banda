/**
 * What Quit Banda asks while Agents work, or terminals where a command
 * runs (ADR 0086, decision 3; ADR 0175, decision 9), in one set of words
 * everywhere: the window's page, macOS's dialog and the menu bar, as
 * `banda stop` asks in a terminal (engine/src/quit.rs, which writes
 * them). Cancel is the default: a stray Quit leaves them working. With
 * none at work, Quit asks nothing.
 */
import type { Engine } from "./engine"
import { QUIT_WORDS } from "./generated/QUIT"
import type { AtWork } from "./generated/machines/AtWork"

/** The question: its title, the line under it, and its two buttons. */
export type QuitAsks = {
  readonly title: string
  readonly detail: string
  /** Quits, and stops what works. */
  readonly quit: string
  /** Leaves it working: the default. */
  readonly cancel: string
}

/** What Quit asks while `at` works on this machine, a Mac (`mac`) or
 * another computer; none while nothing works. */
export function quitAsks(at: AtWork, mac: boolean): QuitAsks | null {
  const counted = (
    [
      [at.agents, QUIT_WORDS.agents],
      [at.terminals, QUIT_WORDS.terminals],
    ] as const
  ).filter(([n]) => n > 0)
  if (counted.length === 0) return null
  const of = <T>(n: number, words: { one: T; many: T }) =>
    n === 1 ? words.one : words.many
  const who = counted
    .map(([n, words]) => of(n, words).replace("{n}", String(n)))
    .join(QUIT_WORDS.and)
  const total = at.agents + at.terminals
  const here = mac ? QUIT_WORDS.mac : QUIT_WORDS.elsewhere
  return {
    title: `${who.charAt(0).toUpperCase()}${who.slice(1)} ${of(total, QUIT_WORDS.work).replace("{here}", here)}`,
    detail: of(total, QUIT_WORDS.stops),
    quit: QUIT_WORDS.quit,
    cancel: QUIT_WORDS.cancel,
  }
}

/** How long Quit waits for the engine to say what is at work. */
const AT_WORK_WITHIN = 2000

/** What Quit takes to be at work where the engine does not say in time:
 * an Agent, so it asks, and Cancel, its default, leaves what may work
 * working. */
const UNSAID: AtWork = { agents: 1, terminals: 0 }

/** What works on `engine`'s machine, which Quit stops: its Agents and the
 * terminals where a command runs, as the engine counts them
 * (`machines.at_work`), the one count the window, the Mac's dialog and
 * `banda stop` ask by (#3000). */
export async function atWork(engine: Engine): Promise<AtWork> {
  let late: ReturnType<typeof setTimeout> | undefined
  try {
    return await Promise.race([
      engine.call("machines.at_work", {}, { once: true }),
      new Promise<never>((_, refuse) => {
        late = setTimeout(() => refuse(new Error("late")), AT_WORK_WITHIN)
      }),
    ])
  } catch {
    return UNSAID
  } finally {
    clearTimeout(late)
  }
}
