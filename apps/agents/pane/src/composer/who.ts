/**
 * What a started Thread's "who" picker shows, from what the engine said
 * (ADR 0114, decisions 4 and 8): the account it runs on, and the rows of
 * its menu, its Harness's accounts first, then the other Harnesses. Pure,
 * so plain tests cover it; the picker only draws it.
 */
import type { AccountList, Limits } from "@banda/contract/harnesses"
import type { Move, Moves } from "../thread/moves"

/** One account in the menu. */
export type WhoRow = {
  move: Move
  /** Its plan and its role, as `Max 20x · default`. */
  about: string
  /** How full its fullest limit window is, in percent, while it has room;
   * none when its limits are not read. */
  used?: number
  /** Its use is past the warning threshold. */
  warns: boolean
  /** It is out, back at `until` when that is said. */
  out?: { until?: number }
  /** It cannot be picked: the Thread runs on it, or it is one of its
   * Harness's and out. */
  idle: boolean
}

/** A part of the menu: its accounts under a title, `Claude Code`, and a
 * line under them that says what a pick of one does, where it needs
 * saying. */
export type WhoGroup = { title: string; rows: WhoRow[]; note?: string }

/** The picker: the account now, and its menu. */
export type Who = {
  now: WhoRow
  /** Its Harness's accounts, which go on in the same session, then the
   * other Harnesses', handed off to. */
  groups: WhoGroup[]
  /** A move to another Harness asks first. */
  confirm: boolean
}

/** The picker of a Thread whose `moves` these are, with each account's
 * plan from `limits`, its role from `roles`, and a warning from `warn`
 * percent on. None when the Thread runs on no account in the list. */
export function whoOf(
  moves: Moves,
  roles: Pick<AccountList, "default" | "fallback"> | undefined,
  limits: readonly Limits[],
  warn: number
): Who | undefined {
  const row = (move: Move): WhoRow => {
    const id = move.harness.id
    const read = limits.find(
      (one) => one.harness === id || one.also?.includes(id)
    )
    const role =
      roles?.default === id
        ? "default"
        : roles?.fallback === id
          ? "fallback"
          : undefined
    const used = move.out ? undefined : move.fullest
    return {
      move,
      about: [read?.plan, role].filter(Boolean).join(" · "),
      used,
      warns: used !== undefined && used >= warn,
      out: move.out && { until: move.out.until },
      idle: move.on || (move.same && !!move.out),
    }
  }
  const same = moves.same.map(row)
  const others = moves.others.map(row)
  const now = same.find((one) => one.move.on)
  if (!now) return undefined
  const groups: WhoGroup[] = [
    {
      title: moves.title,
      rows: same,
      note: same.length > 1 ? "Goes on in the same session." : undefined,
    },
  ]
  if (others.length > 0)
    groups.push({
      title: "Hand off to another agent",
      rows: others,
      note: "Reads this Task's history and goes on from here.",
    })
  return { now, groups, confirm: moves.confirm }
}

/** A new Thread's "who" (ADR 0231, decision 2): every account on, under
 * its Harness's title, each where its Harness's first one stands; the one
 * it starts on ticked. Unlike a move, an out account can be chosen: its
 * first turn meets its limit's card. None while it starts on none. */
export function startsWho(
  moves: Pick<Moves, "same" | "others">,
  titleOf: (harness: string) => string,
  roles: Pick<AccountList, "default" | "fallback"> | undefined,
  limits: readonly Limits[],
  warn: number
): Who | undefined {
  const who = whoOf(
    { ...moves, confirm: false, title: "" },
    roles,
    limits,
    warn
  )
  if (!who) return undefined
  const rows = who.groups.flatMap((group) => group.rows)
  const groups = new Map<string, WhoRow[]>()
  for (const row of rows) {
    const harness = row.move.harness.harness
    groups.set(harness, [
      ...(groups.get(harness) ?? []),
      { ...row, idle: row.move.on },
    ])
  }
  return {
    ...who,
    groups: [...groups].map(([harness, rows]) => ({
      title: titleOf(harness),
      rows,
    })),
  }
}
