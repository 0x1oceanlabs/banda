/**
 * Where a started Thread may move (ADR 0078, decisions 4 and 5), as the
 * model picker lists it under the effort slider: the other accounts of
 * its Harness, which go on with its session at one click, and the other
 * Harnesses, which take its history after a confirmation. Pure, so plain
 * tests cover it.
 */
import type { HarnessView, Limits } from "@banda/contract/harnesses"
import { groupedByHarness } from "@banda/ui/hooks/use-harnesses"
import { outOf } from "./starts-on"

/** One entry the Thread may move to. */
export type Move = {
  harness: HarnessView
  /** It goes on with the Thread's session: an account of its Harness. */
  same: boolean
  /** The Thread runs on it now. */
  on: boolean
  /** The Thread ran on its Harness before: its session goes on there,
   * and it reads only what it missed. */
  back: boolean
  /** How full its fullest limit window is, in percent; none without
   * limits, as an API key's. */
  fullest?: number
  /** It is out: a window spent, named `window`, till `until` when that
   * is said. */
  out?: { until?: number; window?: string }
  /** The subscription its limits were read of, by its first entry: two
   * entries with the same are one account. */
  account?: string
}

/** Where a started Thread may move, whether a move to another Harness
 * asks first: until its first handoff (ADR 0078, decision 5), and what
 * its Harness's accounts are grouped under: `Claude Code`. */
export type Moves = {
  same: Move[]
  others: Move[]
  confirm: boolean
  title: string
}

/** The moves of a Thread on `current`, which ran on the entries `ran`:
 * its Harness's accounts first, then the other Harnesses' entries, each
 * in the list's order. Entries turned off are left out. */
export function movesOf(
  harnesses: readonly HarnessView[],
  current: string,
  ran: readonly string[],
  limits: readonly Limits[],
  now: number
): { same: Move[]; others: Move[] } {
  const here = harnesses.find((one) => one.id === current)
  const sessions = here?.sessions ?? current
  const sessionsOf = (id: string) =>
    harnesses.find((one) => one.id === id)?.sessions ?? id
  const before = new Set(ran.map(sessionsOf))
  const moves = harnesses
    .filter((one) => one.enabled || one.id === current)
    .map((harness): Move => {
      const read = limits.find(
        (one) => one.harness === harness.id || one.also?.includes(harness.id)
      )
      const used = read?.windows.map((window) => window.used) ?? []
      return {
        harness,
        same: harness.sessions === sessions,
        on: harness.id === current,
        back: harness.sessions !== sessions && before.has(harness.sessions),
        fullest: used.length > 0 ? Math.round(Math.max(...used)) : undefined,
        out: outOf(read, now),
        account: read?.harness,
      }
    })
  return {
    same: moves.filter((move) => move.same),
    others: moves.filter((move) => !move.same),
  }
}

/** `moves` where the account the Thread is on is stopped itself: it is out
 * with no reset, whatever its windows have, and so is each entry of its
 * subscription. */
export function stoppedOn(moves: Moves): Moves {
  const { account } = moves.same.find((move) => move.on) ?? {}
  const out = (move: Move): Move =>
    move.on || (account !== undefined && move.account === account)
      ? { ...move, out: {} }
      : move
  return { ...moves, same: moves.same.map(out), others: moves.others.map(out) }
}

/** The accounts a limit's card lists under its chevron (#3996), by
 * Harness: the suggestion first, its Harness's first, then each in the
 * list's order; never the one the Thread is on. */
export function accountsOn(
  moves: Pick<Moves, "same" | "others">,
  suggested?: Move
): [harness: string, moves: Move[]][] {
  const all = [...new Set([suggested, ...moves.same, ...moves.others])]
  const listed = all.flatMap((move) =>
    move && !move.on ? [{ harness: move.harness.harness, move }] : []
  )
  return groupedByHarness(listed).map(([harness, rows]) => [
    harness,
    rows.map((row) => row.move),
  ])
}

/** What going on with `move` keeps, as a row of the accounts says it. */
export function keptBy(move: Move): string {
  if (move.same) return "The same session, nothing lost"
  if (move.back) return "Goes back to its own session"
  return "Gets the Task's history"
}

/** The account `step` places from `current` among its Harness's that are
 * not out, round the list: Ctrl+Shift+↑ and ↓. None when there is no
 * other. */
export function stepped(same: readonly Move[], step: 1 | -1): Move | undefined {
  const at = same.findIndex((move) => move.on)
  if (at < 0) return undefined
  for (let n = 1; n < same.length; n++) {
    const move = same[(at + step * n + same.length * n) % same.length]
    if (!move.out) return move
  }
  return undefined
}

/** The ways on a limit's card offers a Thread that is out (ADR 0078,
 * decision 6; ADR 0093, decision 8), first the main one: the fallback,
 * when it has room, else the account of its Harness with the most room,
 * else another Harness's. Then the best of each kind that is not first.
 * One whose limits are not read, as OpenCode's or an API key's, comes
 * after every one whose limits say it has room. */
export function waysOn(
  same: readonly Move[],
  others: readonly Move[],
  fallback?: string
): Move[] {
  const free = (move: Move) => !move.on && !move.out
  // The most room known: one whose limits are not read, as OpenCode's or
  // an API key's, may have none, and comes after every one that says.
  const spent = (move: Move) => move.fullest ?? Infinity
  const best = (moves: readonly Move[]) =>
    moves
      .filter(free)
      .reduce<Move | undefined>(
        (a, b) => (a && spent(a) <= spent(b) ? a : b),
        undefined
      )
  const kinds = [best(same), best(others)]
  const first = [...same, ...others].find(
    (move) => move.harness.id === fallback && free(move)
  )
  return [...new Set([first, ...kinds])].filter(
    (move): move is Move => move !== undefined
  )
}
