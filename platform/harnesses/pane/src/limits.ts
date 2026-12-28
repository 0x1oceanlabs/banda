import type {
  AccountList,
  Limits,
  LimitWindow,
} from "@banda/contract/harnesses"
import { clock } from "@banda/core/react"
import {
  ago,
  agoOf,
  dayWords,
  HOUR,
  left,
  MINUTE,
  named,
  wakes,
} from "@banda/ui/lib/words"
import { groupedByHarness } from "@banda/ui/hooks/use-harnesses"
import { outOf, usedOf } from "@banda/ui/hooks/use-starts-on"

/** A spent window is exactly 100%. A small use is different from none. */
export function percent(used: number): string {
  if (used > 0 && used < 0.5) return "<1%"
  if (used >= 99.5 && used < 100) return ">99%"
  return `${Math.round(used)}%`
}

/** An account's limits with the share its machine warns at (`[limits]
 * warn`): each is judged by its own machine's. Without one, only what is
 * out asks anything. */
export type Reading = Limits & { warn?: number }

/** One row of Limits, including entries without a reader. The engine
 * already collapsed entries sharing one login. Keep their names with
 * that login instead of showing the others as unavailable. */
export type Entry = {
  id: string
  name: string
  harness: string
  limits?: Reading
  aliases: string[]
  missing?: string
}

export function limitGroups(
  list: AccountList | undefined,
  limits: readonly Reading[],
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
      out: outWords(accounts, now),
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
function callOf(window: LimitWindow, now: number, warn = 100): 0 | 1 | 2 {
  const used = usedOf(window, now)
  if (used >= 100) return 2
  return used >= warn && (aheadOf(window, now) ?? PACE + 1) > PACE ? 1 : 0
}

/** Whether a limit with room left is the Person's to act on: what draws
 * it is then yellow. */
export function warns(window: LimitWindow, now: number, warn?: number) {
  return callOf(window, now, warn) === 1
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

/** How far a window is spent ahead of even spending, in points; none
 * without both ends of the window. */
function aheadOf(window: LimitWindow, now: number): number | undefined {
  const elapsed = elapsedOf(window, now)
  return elapsed === undefined ? undefined : usedOf(window, now) - elapsed
}

/** How a window is spent against even spending, in words. */
export function paceOf(window: LimitWindow, now: number): string | undefined {
  if (usedOf(window, now) >= 100) return "Out"
  const ahead = aheadOf(window, now)
  if (ahead === undefined) return undefined
  if (ahead > PACE) return "Ahead of pace"
  return ahead < -PACE ? "Under pace" : "On pace"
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

/** When a limit runs out where it does before its reset: an estimate from
 * the current window's average, never a rate forecast without a start, or
 * after the window ended. */
function runsOut(window: LimitWindow, now: number): number | undefined {
  const elapsed = elapsedOf(window, now)
  const used = usedOf(window, now)
  if (!elapsed || used >= 100 || used - elapsed <= PACE) return undefined
  return window.resets_at! - window.lasts! + (window.lasts! * elapsed) / used
}

export function paceWords(
  window: LimitWindow,
  now: number
): string | undefined {
  const out = runsOut(window, now)
  if (out === undefined) return undefined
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
 * longest, which says the most of the days ahead. One that warns comes
 * before a fuller one that lasts to its reset. */
export function fullestWindow(
  { windows, warn }: Reading,
  now: number
): LimitWindow | undefined {
  const [first, ...rest] = windows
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
function fullestOf(limits: Limits, now: number): number {
  return Math.max(0, ...limits.windows.map((w) => usedOf(w, now)))
}

/** A Harness's room: its account with the most, the window of it that asks
 * the most, the share spent of that, and what it asks. */
export type Room = {
  harness: string
  best: Reading
  window: LimitWindow
  share: number
  call: 0 | 1 | 2
  /** While no account of the Harness has room (`outWords`). */
  out?: string
}

/** The account with the most room of each Harness that has windows (ADR
 * 0055, decision 2): the lowest fullest window, the first of equals. */
export function roomsOf(limits: readonly Reading[], now: number): Room[] {
  return groupedByHarness(
    limits.map((l) => ({ harness: harnessOf(l), limits: l }))
  ).flatMap(([, accounts]) => {
    const group = accounts
      .map((a) => a.limits)
      .filter((l) => l.windows.length > 0)
    if (group.length === 0) return []
    const best = group.reduce((a, b) =>
      fullestOf(b, now) < fullestOf(a, now) ? b : a
    )
    const window = fullestWindow(best, now)!
    const out = outWords(accounts, now)
    const asks = callOf(window, now, best.warn)
    return {
      harness: harnessName(best),
      best,
      window,
      share: usedOf(window, now),
      // Spent beside an account that nothing limits asks nothing.
      call: asks === 2 && !out ? 0 : asks,
      out,
    }
  })
}

/** What the widget shows: the Harness that asks the most of the Person, of
 * equals the fullest; none while no Harness has windows. */
export function shareOf([first, ...rest]: readonly Room[]): Room | undefined {
  return rest.reduce(
    (a, b) => ((b.call - a!.call || b.share - a!.share) > 0 ? b : a),
    first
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
    : `out, ${backWords(Math.min(...backs), now)}`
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
  machines: readonly (readonly Reading[])[],
  {
    away = [],
    shared,
  }: {
    away?: readonly boolean[]
    shared?: (first: Reading, other: Reading) => void
  } = {}
): Reading[][] {
  const seen = new Map<string, { group: Reading[]; index: number }>()
  const groups: Reading[][] = machines.map(() => [])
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

/** "back in 1h 12m", for an account that is out until then; "out" when
 * its reset is unknown. */
export function backWords(back: number | undefined, now: number): string {
  return back === undefined ? "out" : `back in ${remaining(back, now)}`
}

/** A Harness's name short, for the bar: `Claude`. */
export function shortName(name: string): string {
  return name.trim().split(/\s+/)[0] || name
}

/** The words on hover, a line for each Harness: how much is spent of its
 * account with the most room, and when that has more. "Claude Code 74% ·
 * resets in 3d 12h", "Codex out, back in 1h 12m". */
export function tooltipOf(rooms: readonly Room[], now: number): string {
  return rooms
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

/** An account as a line of the bar's popover. */
export type Row = {
  name: string
  /** Its machine, where another line has its name. */
  machine?: string
  /** The accounts it stands for, the one whose limits it shows first. */
  entries: [Entry, ...Entry[]]
  window: LimitWindow
  call: 0 | 1 | 2
  /** "Fri", when it has room again; "out Tue", "back Wed". */
  when: string
  /** That moment. */
  at?: number
}

/**
 * The lines of a Harness's accounts in the bar's popover, those with limits.
 * One subscription on several machines that says no key (ADR 0221) is a
 * reading of each: they are one line (`sameLimits`), by the last read of a
 * machine that is not away. That joins nothing the bar or a new Task counts
 * by.
 */
export function rowsOf(
  { title, accounts }: { title: string; accounts: readonly Entry[] },
  now: number,
  placeOf: (entry: Entry) => { machine?: string; away?: boolean } = () => ({})
): Row[] {
  const before = (a: Entry, b: Entry) =>
    Number(!!placeOf(b).away) - Number(!!placeOf(a).away) ||
    (a.limits!.read_at ?? 0) - (b.limits!.read_at ?? 0)

  const same: Row["entries"][] = []
  for (const entry of accounts) {
    if (!entry.limits?.windows.length) continue
    const of = same.find(([first]) => sameLimits(first, entry, now))
    if (!of) same.push([entry])
    else if (before(entry, of[0]) > 0) of.unshift(entry)
    else of.push(entry)
  }
  const rows = same.map((entries) => rowOf(entries, title, now))
  return rows.map((row) => {
    const twice = rows.filter(({ name }) => name === row.name).length > 1
    return twice ? { ...row, machine: placeOf(row.entries[0]).machine } : row
  })
}

/** The Harnesses of the bar's popover, each with its lines. An account with
 * no limits is Settings' and the Usage page's to say. */
export function linesOf(
  groups: readonly { id: string; title: string; accounts: readonly Entry[] }[],
  now: number,
  placeOf?: Parameters<typeof rowsOf>[2]
) {
  return groups.flatMap((group) => {
    const rows = rowsOf(group, now, placeOf)
    if (rows.length === 0) return []
    const none = group.accounts.filter((a) => !a.limits?.windows.length)
    // "Antigravity CLI (Gemini)" has no room for whose it is.
    const title = group.title.replace(/ \(.+\)$/, "")
    return {
      id: group.id,
      title,
      // The only account goes by its Harness.
      rows: rows.length === 1 ? [{ ...rows[0]!, name: title }] : rows,
      // By what the lines show, not by a reading they left behind.
      out: outWords([...rows.map((row) => row.entries[0]), ...none], now),
    }
  })
}

/** Whether two readings are to the eye one account's: of one address, or of
 * one name where a sign-in says none, with every limit they share starting
 * again at the same moment. */
function sameLimits(a: Entry, b: Entry, now: number): boolean {
  const [one, other] = [a.limits!, b.limits!]
  const named =
    one.email && other.email ? one.email === other.email : a.name === b.name
  const apart = one.windows.flatMap(({ id, resets_at }) => {
    const again = other.windows.find((w) => w.id === id)?.resets_at
    // One that passed says only that its machine read it earlier.
    return resets_at && again && Math.min(resets_at, again) > now
      ? Math.abs(resets_at - again)
      : []
  })
  return named && apart.length > 0 && apart.every((ms) => ms < 5 * MINUTE)
}

function rowOf(entries: Row["entries"], title: string, now: number): Row {
  const limits = entries[0].limits!
  const window = fullestWindow(limits, now)!
  const call = callOf(window, now, limits.warn)
  const early = call === 1 ? runsOut(window, now) : undefined
  const at =
    call === 2 ? outOf(limits, now)?.until : (early ?? window.resets_at)
  const day = at === undefined || at <= now ? undefined : dayWords(at, now)
  const lead = call === 2 ? "back " : early ? "out " : ""
  const when = day ? lead + day : call === 2 ? "out" : "—"
  return { name: nameOf(entries, title), entries, window, call, when, at }
}

/** What tells an account from the others of its Harness: each name it has.
 * The first entry of a Harness has the Harness's own, so an account with no
 * other goes by its address. */
function nameOf(entries: Row["entries"], title: string): string {
  const names = new Set(entries.flatMap((e) => [e.name, ...e.aliases]))
  names.delete(title)
  const address = entries.find((e) => e.limits?.email)?.limits!.email
  return [...names].join(", ") || address?.split("@")[0] || title
}

/** What the popover says over its lines, only while something is asked of
 * the Person: each Harness that is out, then what is about to be. */
export function noticesOf(
  groups: readonly { title: string; out?: string; rows: readonly Row[] }[],
  now: number
): { call: 1 | 2; words: string }[] {
  const outs = groups.flatMap(({ title, out }) =>
    out ? [{ call: 2 as const, words: `${title} is ${out}` }] : []
  )
  const near = groups.flatMap(({ rows }) =>
    rows.filter((row) => row.call === 1)
  )
  const [one] = near
  if (!one) return outs
  const names = near.map(({ name, machine }) =>
    machine ? `${name} on ${machine}` : name
  )
  const early = runsOut(one.window, now)
  const words =
    near.length > 1
      ? `${named(names)} are close to running out`
      : early === undefined
        ? `${names[0]} is at ${percent(usedOf(one.window, now))}`
        : `${names[0]} runs out ${wakes(early, now)}, ${left(one.window.resets_at!, early)} before reset`
  return [...outs, { call: 1, words }]
}
