/**
 * The Questions the Apps draw themselves in the Slot `thread.docked`
 * (ADR 0132, #2030): a filler claims one its own App asked, and the
 * Thread draws no drawer for it until the claim is let go. Pure, so
 * plain tests cover it; `Docked.tsx` keeps them.
 */
import { type Asked, byApp } from "./state"

/** `claimed`, the Questions claimed by their items' ids, with `ask`
 * claimed once more: two fillers may claim one. */
export const withClaim = (
  claimed: readonly string[],
  ask: string
): readonly string[] => [...claimed, ask]

/** `claimed` with one claim of `ask` let go; the same list when it has
 * none. */
export function withoutClaim(
  claimed: readonly string[],
  ask: string
): readonly string[] {
  const at = claimed.indexOf(ask)
  return at < 0 ? claimed : claimed.toSpliced(at, 1)
}

/**
 * The Question the Thread draws its drawer for: `asking`, the one its
 * Agent waits on, unless an App asked it and a filler claimed it. A
 * Harness's Question is never an App's to draw, whatever is claimed.
 */
export function drawerOf(
  asking: Asked | undefined,
  claimed: readonly string[]
): Asked | undefined {
  return asking && !drawnByApp(asking, claimed) ? asking : undefined
}

/** Whether `ask`'s own App draws it, as a filler claimed it. */
export function drawnByApp(ask: Asked, claimed: readonly string[]): boolean {
  return byApp(ask.body) && claimed.includes(ask.id)
}
