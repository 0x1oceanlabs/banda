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

export function toneOf(used: number, warn: number): string | undefined {
  return used >= 100
    ? "text-destructive"
    : used >= warn
      ? "text-warning"
      : undefined
}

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
  if (used - elapsed > 5)
    return { words: "Ahead of pace", tone: "text-warning" }
  if (elapsed - used > 5)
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
    used - elapsed <= 5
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
export function harnessName(limits: Limits): string {
  return limits.title ?? BEFORE_TITLE[harnessOf(limits)] ?? limits.name
}

/** An account's fullest window, the one its line shows; of equals the
 * longest, which says the most of the days ahead. */
export function fullestWindow(
  limits: Limits,
  now: number
): LimitWindow | undefined {
  const [first, ...rest] = limits.windows
  return rest.reduce((a, b) => {
    const more = usedOf(b, now) - usedOf(a!, now)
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

/** A Harness's room: its account with the most, and that account's
 * share spent. */
export type Room = { harness: string; best: Limits; share: number }

/** The account with the most room of each Harness (ADR 0055, decision
 * 2): the lowest fullest window, the first of equals. */
export function roomsOf(limits: readonly Limits[], now: number): Room[] {
  return harnessGroups(limits).map((group) => {
    const best = group.reduce((a, b) =>
      fullestOf(b, now) < fullestOf(a, now) ? b : a
    )
    return { harness: harnessName(best), best, share: fullestOf(best, now) }
  })
}

/** What the widget shows: of the best account of each Harness, the
 * fullest; none while no Harness has windows. */
export function shareOf(
  limits: readonly Limits[],
  now: number
): Room | undefined {
  const rooms = roomsOf(limits, now)
  return rooms.length === 0
    ? undefined
    : rooms.reduce((a, b) => (b.share > a.share ? b : a))
}

/** Whether an account is out while another of its Harness has room: work
 * can go on there, so the widget marks it. */
export function someOut(limits: readonly Limits[], now: number): boolean {
  return harnessGroups(limits).some(
    (group) =>
      group.some((l) => fullestOf(l, now) >= 100) &&
      group.some((l) => fullestOf(l, now) < 100)
  )
}

/**
 * Each machine's accounts, an account once (ADR 0120, decision 5): one
 * signed in on two machines, the same Harness and the same address, is
 * one account with one set of Limits, and stands with the first live machine
 * that has it, as `also` leaves one entry of an account on one machine.
 * An account whose Harness says no address is its machine's own.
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
      const email = each.email?.trim().toLowerCase()
      const key = email && JSON.stringify([harnessOf(each), email])
      const found = key ? seen.get(key) : undefined
      if (!found) {
        if (key) seen.set(key, { group, index: group.length })
        group.push(each)
        continue
      }
      const first = found.group[found.index]!
      shared?.(first, each)
      // Display the latest successful reading. Account identity, aliases
      // and the target of an action always stay with the first machine.
      if (
        !away[i] &&
        each.windows.length &&
        !each.failed &&
        (!first.windows.length || (each.read_at ?? 0) > (first.read_at ?? 0))
      ) {
        found.group[found.index] = {
          ...first,
          windows: each.windows,
          read_at: each.read_at,
          plan: each.plan ?? first.plan,
          failed: undefined,
          note: undefined,
        }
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

/** The line on hover: each Harness, and for each account its fullest
 * window, or when it has room again. "Claude Code: Personal Weekly 74% ·
 * Work out, back in 1h 12m · Codex: Weekly 4%". */
export function tooltipOf(limits: readonly Limits[], now: number): string {
  return harnessGroups(limits)
    .map((group) => {
      const harness = harnessName(group[0]!)
      const accounts = group.map((l) => {
        const name = l.name === harness ? "" : `${l.name} `
        const failed = l.failed ? ` (${l.failed.why})` : ""
        if (fullestOf(l, now) >= 100) {
          const back = backWords(l, now)
          return `${name}out${back === "out" ? "" : `, ${back}`}${failed}`
        }
        const fullest = l.windows.reduce((a, b) =>
          usedOf(b, now) > usedOf(a, now) ? b : a
        )
        const amount = percent(usedOf(fullest, now))
        const pending = awaiting(fullest, now) ? " (awaiting read)" : ""
        return `${name}${fullest.label} ${amount}${pending}${failed}`
      })
      return `${harness}: ${accounts.join(" · ")}`
    })
    .join(" · ")
}

/** The short time becomes a calendar date past a week. */
export function readAge(at: number, now: number): string {
  const age = ago(at, now)
  return agoOf(at, now).kind === "count" ? `${age} ago` : age
}

/** The oldest read of the accounts read: what "Read 2m ago" says. */
export function readAtOf(limits: readonly Limits[]): number | undefined {
  const reads = limits.flatMap((l) =>
    l.read_at === undefined ? [] : [l.read_at]
  )
  return reads.length === 0 ? undefined : Math.min(...reads)
}
