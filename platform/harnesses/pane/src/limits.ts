import type {
  AccountList,
  Limits,
  LimitWindow,
} from "@banda/contract/harnesses"
import { clock } from "@banda/core/react"
import { ago, agoOf, HOUR, MINUTE } from "@banda/ui/lib/words"
import { groupedByHarness } from "@banda/ui/hooks/use-harnesses"
import { outOf, usedOf } from "@banda/ui/hooks/use-starts-on"

/** A spent window is exactly 100%. A small use is different from none. */
export function percent(used: number): string {
  if (used > 0 && used < 0.5) return "<1%"
  if (used >= 99.5 && used < 100) return ">99%"
  return `${Math.round(used)}%`
}

/** One row of Limits, including entries without a reader. The engine
 * already collapsed entries sharing one login. Keep their names with
 * that login instead of showing the others as unavailable. */
export type Entry = {
  id: string
  name: string
  harness: string
  limits?: Limits
  aliases: string[]
  missing?: string
}

export function limitGroups(
  list: AccountList | undefined,
  limits: readonly Limits[],
  now: number,
  /** An entry's ID on its machine, for one the list does not name. */
  local: (id: string) => string = (id) => id
) {
  const views = list?.accounts ?? []
  const by = new Map(limits.map((l) => [l.harness, l]))
  const shared = new Set(limits.flatMap((l) => l.also ?? []))
  const entries: Entry[] = []
  for (const view of views) {
    const l = by.get(view.id)
    by.delete(view.id)
    if (!view.enabled || shared.has(view.id)) continue
    entries.push({
      id: view.id,
      name: view.name,
      harness: l?.kind ?? view.harness,
      limits: l,
      aliases: (l?.also ?? []).map(
        (id) => views.find((v) => v.id === id)?.name ?? local(id)
      ),
      missing:
        view.kind === "gateway"
          ? "Gateway"
          : view.kind === "api"
            ? "API key"
            : "Limits unavailable",
    })
  }
  // Limits may arrive before the list, or the list may be refused.
  for (const l of by.values()) {
    entries.push({
      id: l.harness,
      name: l.name,
      harness: harnessOf(l),
      limits: l,
      aliases: (l.also ?? []).map(local),
    })
  }
  return groupedByHarness(entries).map(([id, accounts]) => {
    const known = accounts.flatMap((a) => (a.limits ? [a.limits] : []))
    const title =
      list?.harnesses.find((h) => h.id === id)?.title ??
      (known[0] ? harnessName(known[0]) : accounts[0]!.name)
    // What each line shows: one word above them where it is the same.
    const windows = known.flatMap((l) => fullestWindow(l, now) ?? [])
    const common = windows.every((w) => w.label === windows[0]?.label)
    // An unread login does not choose the heading. A known window with
    // no plan, or a gateway beside a plan, must not inherit another's.
    const plans = new Set(
      known.filter((l) => l.plan || l.windows.length).map((l) => l.plan)
    )
    const plan =
      plans.size === 1 &&
      known.length === accounts.length &&
      known.every((l) => l.plan || !l.note)
        ? [...plans][0]
        : undefined
    return {
      id,
      title,
      accounts,
      window: common ? windows[0]?.label : undefined,
      plan,
    }
  })
}

/** A window that reset is empty to the engine. A reader still has to
 * confirm the new share before the Pane can show a measured zero. */
export function awaiting(window: LimitWindow, now: number): boolean {
  return window.resets_at !== undefined && window.resets_at <= now
}

/** What a limit asks of the Person: 2 it is out, 1 it is near and runs
 * out before it resets, 0 nothing. One with no known pace is near by its
 * share alone (ADR 0223, decision 2). */
function callOf(window: LimitWindow, now: number, warn: number): 0 | 1 | 2 {
  const used = usedOf(window, now)
  if (used >= 100) return 2
  if (used < warn) return 0
  const elapsed = elapsedOf(window, now)
  return elapsed === undefined || used - elapsed > PACE ? 1 : 0
}

/** The colour of each call. */
const TONES = [undefined, "text-warning", "text-destructive"] as const

/** A limit's colour, only while it asks something of the Person. */
export function toneOf(window: LimitWindow, now: number, warn: number) {
  return TONES[callOf(window, now, warn)]
}

/** How far from even spending is still on pace, in points. */
const PACE = 5

/** Even spending, only when the provider gave both ends of the window. */
export function elapsedOf(
  window: LimitWindow,
  now: number
): number | undefined {
  if (
    window.resets_at === undefined ||
    !window.lasts ||
    window.resets_at <= now
  )
    return undefined
  return Math.max(
    0,
    Math.min(100, (1 - (window.resets_at - now) / window.lasts) * 100)
  )
}

/** How a window is spent against even spending, as the Usage Pane says
 * it; none without both ends of the window. */
export function paceOf(
  window: LimitWindow,
  now: number
): { words: string; tone: string } | undefined {
  const used = usedOf(window, now)
  if (used >= 100) return { words: "Out", tone: "text-destructive" }
  const elapsed = elapsedOf(window, now)
  if (elapsed === undefined) return undefined
  if (used - elapsed > PACE)
    return { words: "Ahead of pace", tone: "text-warning" }
  if (elapsed - used > PACE)
    return { words: "Under pace", tone: "text-muted-foreground" }
  return { words: "On pace", tone: "text-muted-foreground" }
}

export function remaining(at: number, now: number): string {
  const minutes = Math.max(1, Math.ceil((at - now) / MINUTE))
  if (minutes < 60) return `${minutes}m`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return `${hours}h` + (minutes % 60 ? ` ${minutes % 60}m` : "")
  return `${Math.floor(hours / 24)}d` + (hours % 24 ? ` ${hours % 24}h` : "")
}

export function resetWords(window: LimitWindow, now: number): string {
  if (window.resets_at === undefined) return "Reset unknown"
  if (window.resets_at <= now) return "Reset passed · awaiting read"
  return `${usedOf(window, now) >= 100 ? "back in" : "resets in"} ${remaining(window.resets_at, now)}`
}

/** An estimate from the current window's average, never a rate forecast
 * without a start, or after the window ended. */
export function paceWords(
  window: LimitWindow,
  now: number
): string | undefined {
  const elapsed = elapsedOf(window, now)
  const used = usedOf(window, now)
  if (
    window.kind !== "weekly" ||
    elapsed === undefined ||
    elapsed <= 0 ||
    used >= 100 ||
    used - elapsed <= PACE
  )
    return undefined
  const out =
    window.resets_at! - window.lasts! + (window.lasts! * elapsed) / used
  return `At this pace, out ${clock(out, now, { hours: 24 })}, ${remaining(window.resets_at!, out)} early`
}

export function staleOf(limits: Limits, now: number): boolean {
  return (
    limits.failed !== undefined &&
    (limits.read_at === undefined || now - limits.read_at > HOUR / 2)
  )
}

/** Which Harness an account is of: its kind, else its entry's ID. */
export function harnessOf(limits: Limits): string {
  return limits.kind ?? limits.harness
}

/** What an engine from before `Limits.title` did not say. Remove once no
 * machine runs one. */
const BEFORE_TITLE: Readonly<Record<string, string>> = {
  claude: "Claude Code",
  codex: "Codex",
}

/** The Harness's name, as its machine says it: `Claude Code`. */
function harnessName(limits: Limits): string {
  return limits.title ?? BEFORE_TITLE[harnessOf(limits)] ?? limits.name
}

/** An account's fullest window, the one its line shows; of equals the
 * longest, which says the most of the days ahead. With `warn`, one that
 * runs out early comes before a fuller one that lasts. */
export function fullestWindow(
  limits: Limits,
  now: number,
  warn = 100
): LimitWindow | undefined {
  const [first, ...rest] = limits.windows
  return rest.reduce((a, b) => {
    const more =
      callOf(b, now, warn) - callOf(a!, now, warn) ||
      usedOf(b, now) - usedOf(a!, now)
    const longer = (b.lasts ?? 0) > (a!.lasts ?? 0)
    return more > 0 || (more === 0 && longer) ? b : a
  }, first)
}

/** The share spent of an account's fullest window: at 100 the account
 * is out. */
export function fullestOf(limits: Limits, now: number): number {
  return Math.max(0, ...limits.windows.map((w) => usedOf(w, now)))
}

/** The accounts that have windows, by Harness, each Harness where its
 * first account stands. */
export function harnessGroups(limits: readonly Limits[]): Limits[][] {
  const groups = new Map<string, Limits[]>()
  for (const l of limits) {
    if (l.windows.length === 0) continue
    const group = groups.get(harnessOf(l))
    if (group) group.push(l)
    else groups.set(harnessOf(l), [l])
  }
  return [...groups.values()]
}

/** A Harness's room: its account with the most, the window of it that asks
 * the most, the share spent of that, and what it asks. */
export type Room = {
  harness: string
  best: Limits
  window: LimitWindow
  share: number
  call: 0 | 1 | 2
  tone: (typeof TONES)[number]
  /** While no account of the Harness has room (`outWords`). */
  out?: string
}

/** The account with the most room of each Harness (ADR 0055, decision
 * 2): the lowest fullest window, the first of equals. */
export function roomsOf(
  limits: readonly Limits[],
  now: number,
  warn: number
): Room[] {
  return harnessGroups(limits).map((group) => {
    const best = group.reduce((a, b) =>
      fullestOf(b, now) < fullestOf(a, now) ? b : a
    )
    const window = fullestWindow(best, now, warn)!
    const out = outWords(
      limits
        .filter((l) => harnessOf(l) === harnessOf(best))
        .map((limits) => ({ limits })),
      now
    )
    const asks = callOf(window, now, warn)
    // Spent beside an account that nothing limits asks nothing.
    const call = asks === 2 && !out ? 0 : asks
    return {
      harness: harnessName(best),
      best,
      window,
      share: usedOf(window, now),
      call,
      tone: TONES[call],
      out,
    }
  })
}

/** What the widget shows: of the best account of each Harness, the one
 * that asks the most of the Person, of equals the fullest; none while no
 * Harness has windows. */
export function shareOf(
  limits: readonly Limits[],
  now: number,
  warn: number
): Room | undefined {
  const rooms = roomsOf(limits, now, warn)
  return rooms.length === 0
    ? undefined
    : rooms.reduce((a, b) =>
        (b.call - a.call || b.share - a.share) > 0 ? b : a
      )
}

/** "out, back in 2h 14m", by the first to come back, while no account of a
 * Harness has room; none while one has, or may: an account Banda reads no
 * limits of, as a gateway, is not known to be out. */
export function outWords(
  accounts: readonly Pick<Entry, "limits">[],
  now: number
): string | undefined {
  if (accounts.some(({ limits }) => !limits || limits.unlimited))
    return undefined
  const outs = accounts
    .filter(({ limits }) => limits!.windows.length > 0)
    .map(({ limits }) => outOf(limits, now))
  if (outs.length === 0 || outs.some((out) => !out)) return undefined
  const backs = outs.flatMap((out) => out?.until ?? [])
  return backs.length === 0
    ? "out"
    : `out, back in ${remaining(Math.min(...backs), now)}`
}

/** Why an account shows no limit, in words. */
export function saysOf({ limits, missing }: Entry): string | undefined {
  if (!limits) return missing
  return (
    limits.failed?.why ??
    limits.note ??
    (limits.read_at === undefined ? "Awaiting read" : "No limits reported")
  )
}

/**
 * Each machine's accounts, a subscription once (ADR 0221): one signed in on
 * two machines has one set of Limits, and stands with the first live machine
 * that has it, as `also` leaves one entry of it on one machine. One whose
 * sign-in names no subscription, or whose machine's Banda says none, is its
 * machine's own: an address does not join two.
 */
export function onceOf(
  machines: readonly (readonly Limits[])[],
  {
    away = [],
    shared,
  }: {
    away?: readonly boolean[]
    shared?: (first: Limits, other: Limits) => void
  } = {}
): Limits[][] {
  const seen = new Map<string, { group: Limits[]; index: number }>()
  const groups: Limits[][] = machines.map(() => [])
  // A cached copy can stand on its own. It must never displace a live
  // account or replace its current values, even if its clock is ahead.
  const order = machines
    .map((_, i) => i)
    .sort((a, b) => Number(!!away[a]) - Number(!!away[b]))
  for (const i of order) {
    const group = groups[i]!
    for (const each of machines[i]!) {
      const key = each.subscription
      const found = key ? seen.get(key) : undefined
      if (!found) {
        if (key) seen.set(key, { group, index: group.length })
        group.push(each)
        continue
      }
      const first = found.group[found.index]!
      shared?.(first, each)
      // The reading that worked last is shown, whole. The account, its
      // aliases and the target of an action stay with the first machine.
      const later = (each.read_at ?? 0) > (first.read_at ?? 0)
      found.group[found.index] = {
        ...first,
        email: first.email ?? each.email,
        ...(!away[i] &&
          later && {
            plan: each.plan,
            windows: each.windows,
            read_at: each.read_at,
            note: each.note,
            failed: each.failed,
          }),
      }
    }
  }
  return groups
}

/** "back in 1h 12m", for an account that is out; "out" when its reset is
 * unknown. */
export function backWords(limits: Limits, now: number): string {
  const back = outOf(limits, now)?.until
  return back === undefined ? "out" : `back in ${remaining(back, now)}`
}

/** A Harness's name short, for the bar: `Claude`. */
export function shortName(name: string): string {
  return name.trim().split(/\s+/)[0] || name
}

/** The words on hover, a line for each Harness: how much is spent of its
 * account with the most room, and when that has more. "Claude Code 74% ·
 * resets in 3d 12h", "Codex out, back in 1h 12m". */
export function tooltipOf(
  limits: readonly Limits[],
  now: number,
  warn: number
): string {
  return roomsOf(limits, now, warn)
    .map(({ harness, best, window, share, out }) => {
      const failed = best.failed ? ` (${best.failed.why})` : ""
      if (out) return `${harness} ${out}${failed}`
      const more = awaiting(window, now)
        ? " · awaiting read"
        : window.resets_at === undefined
          ? ""
          : ` · ${resetWords(window, now)}`
      return `${harness} ${percent(share)}${more}${failed}`
    })
    .join("\n")
}

/** The short time becomes a calendar date past a week. */
export function readAge(at: number, now: number): string {
  const age = ago(at, now)
  return agoOf(at, now).kind === "count" ? `${age} ago` : age
}

/** The accounts that show no limit, by why: those of one reason take one
 * line, a name once, with the machines `on` gives its accounts. */
export function limitless(
  accounts: readonly Entry[],
  on: (entry: Entry) => string | undefined = () => undefined
): { says: string; names: string }[] {
  const lines = new Map<string, Map<string, string[]>>()
  for (const entry of accounts) {
    if (entry.limits?.windows.length) continue
    const says = saysOf(entry) ?? ""
    const names = lines.get(says) ?? new Map<string, string[]>()
    const machine = on(entry)
    names.set(entry.name, [
      ...(names.get(entry.name) ?? []),
      ...(machine ? [machine] : []),
    ])
    lines.set(says, names)
  }
  return [...lines].map(([says, names]) => ({
    says,
    names: [...names]
      .map(([name, machines]) =>
        machines.length > 0 ? `${name} (${machines.join(", ")})` : name
      )
      .join(", "),
  }))
}
