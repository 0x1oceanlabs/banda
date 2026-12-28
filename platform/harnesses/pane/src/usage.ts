/**
 * The Usage page's numbers (ADR 0216, decision 4): the engine's rows, by
 * UTC day, Harness entry, Task and model, summed by day and Harness, by
 * account, and by where they went.
 */
import type { Params } from "@banda/contract"
import type {
  AccountList,
  UsageNow,
  UsageRead,
  UsageRow,
  UsageTokens,
  UsageTotal,
} from "@banda/contract/harnesses"
import { DAY } from "@banda/ui/lib/words"
import type { Entry, limitGroups } from "./limits"

type Group = ReturnType<typeof limitGroups>[number]

/** A Harness entry whose journals or usage an answer has. */
export type Account = {
  /** The entry's ID, which the rows and the limits name. */
  id: string
  /** The entry's name in harnesses.toml: `Work`. */
  name: string
  /** The Harness it runs, as its machine titles it: `Claude Code`. None
   * when the machine gives no title. */
  harness?: string
  /** The Harness's ID; none of an entry the list no longer has. */
  kind?: string
}

/** The entries an answer is of: those whose journals are read, then any
 * whose usage it still has, as one turned off or gone. */
export function entriesOf(usage: UsageNow): Set<string> {
  const found = new Set(usage.reads.map((read) => read.harness))
  for (const row of usage.rows) found.add(row.harness)
  return found
}

/**
 * The accounts the Pane shows: each journal source the engine names, in
 * the order of harnesses.toml, each with its Harness's title as its machine
 * says it. An entry the list no longer has comes last, named by its ID.
 */
export function accountsOf(
  answer: AccountList | undefined,
  named: Iterable<string>
): Account[] {
  const wanted = new Set(named)
  const accounts: Account[] = []
  const list = answer?.accounts ?? []
  for (const view of list) {
    if (!wanted.delete(view.id)) continue
    accounts.push({
      id: view.id,
      name: view.name,
      harness: answer?.harnesses.find((one) => one.id === view.harness)?.title,
      kind: view.harness,
    })
  }
  for (const id of wanted) accounts.push({ id, name: id })
  // Disambiguate on this machine, before replacing the local ID by a
  // combined key. Two Work entries can live on the same machine.
  const seen = new Set<string>()
  const repeated = new Set<string>()
  for (const { name } of accounts) {
    if (seen.has(name)) repeated.add(name)
    seen.add(name)
  }
  for (const account of accounts)
    if (repeated.has(account.name)) account.name += " · " + account.id
  return accounts
}

/** What a chart counts of a total. */
export type Sum = Omit<UsageTotal, "sessions">
export type Measure = (total: Sum) => number

export const tokensOf = (tokens: UsageTokens): number =>
  tokens.input + tokens.cache_read + tokens.cache_write + tokens.output

export const COST: Measure = (total) => total.cost_usd
export const TOKENS: Measure = (total) => tokensOf(total.tokens)

const ZERO: Sum = {
  tokens: { input: 0, cache_read: 0, cache_write: 0, output: 0 },
  prompts: 0,
  requests: 0,
  cost_usd: 0,
  unpriced: 0,
}

/** Sessions overlap across days and models. Only the engine knows the
 * distinct count, so sessions cannot be summed here. */
function plus(a: Sum, b: Sum): Sum {
  return {
    tokens: {
      input: a.tokens.input + b.tokens.input,
      cache_read: a.tokens.cache_read + b.tokens.cache_read,
      cache_write: a.tokens.cache_write + b.tokens.cache_write,
      output: a.tokens.output + b.tokens.output,
    },
    prompts: a.prompts + b.prompts,
    requests: a.requests + b.requests,
    cost_usd: a.cost_usd + b.cost_usd,
    unpriced: a.unpriced + b.unpriced,
  }
}

/** Pick copies after filtering. If the Person leaves just one machine's
 * journal on, it still includes every request it saw. A streaming message
 * can be more complete on one machine. Prefer a price on a tie. */
export function distinct(rows: readonly UsageRow[]): UsageRow[] {
  const found = new Map<string, UsageRow>()
  const whole: UsageRow[] = []
  for (const row of rows) {
    if (!row.record) {
      whole.push(row)
      continue
    }
    const last = found.get(row.record)
    if (
      !last ||
      TOKENS(row.total) > TOKENS(last.total) ||
      (TOKENS(row.total) === TOKENS(last.total) &&
        (row.total.unpriced < last.total.unpriced ||
          // The machine whose Task it was knows whose it is.
          (row.total.unpriced === last.total.unpriced &&
            !!row.task &&
            !last.task)))
    ) {
      found.set(row.record, row)
    }
  }
  return whole.concat([...found.values()])
}

/** Every row summed. */
export function totalOf(rows: readonly { total: Sum }[]): Sum {
  return rows.reduce((sum, row) => plus(sum, row.total), ZERO)
}

/** What each entry spent of `rows`, once each, and what ran outside Banda
 * in the folder it shares: the sum over the entries that are one login. */
export function spentBy(rows: readonly UsageRow[]) {
  const by = new Map<string, { own: Sum; outside: Sum }>()
  for (const { harness, outside, total } of rows) {
    let sums = by.get(harness)
    if (!sums) by.set(harness, (sums = { own: ZERO, outside: ZERO }))
    const side = outside ? "outside" : "own"
    sums[side] = plus(sums[side], total)
  }
  return (ids: Iterable<string>, side: "own" | "outside" = "own"): Sum => {
    let sum = ZERO
    for (const id of new Set(ids)) {
      const sums = by.get(id)
      if (sums) sum = plus(sum, sums[side])
    }
    return sum
  }
}

/** A sum's cost in words. */
export const costWords = (sum: Sum): string =>
  unpriced(sum) ? "Unpriced" : dollars(sum.cost_usd)

/** How much of what was read came from the cache; none before any read. */
export function hitRate(tokens: UsageTokens): number | undefined {
  const read = tokens.input + tokens.cache_read
  return read > 0 ? tokens.cache_read / read : undefined
}

/** What a chart stacks: a Harness, by its section's ID. */
export type Series = { id: string; key: string; name: string; colour: string }

/** One day of a chart: its UTC midnight, and each Harness's value under
 * its key. */
export type Day = { day: number } & { [key: string]: number | null }

/** The UTC midnight of the day `at` is in. */
export const dayOf = (at: number): number => Math.floor(at / DAY) * DAY

/**
 * Each UTC day from `since` to `until`, an empty one too, with the values
 * of its rows under the key `keys` has for their entry.
 */
export function daysOf(
  rows: readonly UsageRow[],
  keys: ReadonlyMap<string, string>,
  measure: Measure,
  since: number,
  until: number
): Day[] {
  const days: Day[] = []
  const at = new Map<number, Day>()
  for (let day = dayOf(since); day < until; day += DAY) {
    const empty: Day = { day }
    days.push(empty)
    at.set(day, empty)
  }
  for (const row of rows) {
    const day = at.get(row.day)
    const key = keys.get(row.harness)
    if (!day || !key || !row.total.requests) continue
    // A day with only unknown prices is a gap. A known cost, including
    // an explicit zero, takes precedence in either row order.
    if (measure === COST && unpriced(row.total)) day[key] ??= null
    else day[key] = (day[key] ?? 0) + measure(row.total)
  }
  const every = new Set(keys.values())
  for (const day of days) {
    for (const key of every) {
      if (!(key in day)) day[key] = 0
    }
  }
  return days
}

/** The change from `before` to `now`, as a share; none from nothing. */
export function deltaOf(now: number, before: number): number | undefined {
  return before > 0 ? (now - before) / before : undefined
}

/** A change as words: a share while under double, else how many times
 * as much, as `×118` rather than `+11700%`. */
export function changeWords(delta: number): string {
  if (delta < 1) {
    return `${delta >= 0 ? "+" : "−"}${Math.round(Math.abs(delta) * 100)}%`
  }
  const times = delta + 1
  return `×${times < 10 ? times.toFixed(1).replace(/\.0$/, "") : Math.round(times).toLocaleString("en")}`
}

/** How far back the page looks. */
export type Period = "24h" | "7d" | "30d" | "90d"

export const PERIODS: readonly Period[] = ["24h", "7d", "30d", "90d"]

/** How the engine keeps them: 92 days back. */
const KEPT = 92 * DAY

/**
 * What a period asks the engine, at `now`: the last 24 hours, or that many
 * UTC days, today's so far the last; and the same length just before, when
 * the engine still keeps it.
 */
export function spanOf(
  period: Period,
  now: number
): {
  since: number
  until: number
  before?: { since: number; until: number }
} {
  const since =
    period === "24h"
      ? now - DAY
      : dayOf(now) - (Number.parseInt(period) - 1) * DAY
  const length = now - since
  const before = { since: since - length, until: since }
  // A minute's room, as the engine reads its clock after the window's.
  return before.since > now - KEPT + 60_000
    ? { since, until: now, before }
    : { since, until: now }
}

/** Dollars, to the cent below 10, and nothing is `$0`. */
export function dollars(value: number): string {
  if (value > 0 && value < 0.005) return "<$0.01"
  if (value >= 1000) return `$${Math.round(value).toLocaleString("en")}`
  return `$${value.toFixed(value && value < 10 ? 2 : 0)}`
}

/** A count of tokens in short: `840`, `12k`, `3.4M`, `1.2B`. */
export function count(value: number): string {
  if (value >= 1e9) return `${(value / 1e9).toFixed(1)}B`
  if (value >= 1e6) return `${(value / 1e6).toFixed(1)}M`
  if (value >= 1e3) return `${Math.round(value / 1e3)}k`
  return `${Math.round(value)}`
}

export function unit(value: number, word: string) {
  return value === 1 ? word : `${word}s`
}

/** One scan per open Pane and machine. A period picked during the first
 * scan waits for it too. Both intervals then see the indexed journals. */
export type Counted = UsageNow & {
  before?: UsageNow
  /** Machines left out of the combined answer and why. */
  missing?: string[]
  mixedPrices?: boolean
}

export function counterFor(
  call: (args: Params<"harnesses.usage">) => Promise<UsageNow>,
  across = false
) {
  let scanned = false
  let pending: Promise<UsageNow> | undefined
  const grouping = across ? { split_sessions: [] } : { by_task: true }
  return async (period: Period, now = Date.now()): Promise<Counted> => {
    if (pending) await pending
    const { since, until, before } = spanOf(period, now)
    const request = call({ since, until, read: !scanned, ...grouping })
    if (!scanned) {
      pending = request
        .then((usage) => {
          scanned = usage.reading
          return usage
        })
        .finally(() => {
          pending = undefined
        })
    }
    const usage = await (pending ?? request)
    if (!before || !usage.reading) return usage
    // A previous interval can be unavailable even when the current one
    // succeeded. Losing a comparison must not hide a machine's usage.
    // One machine's is only summed, so it needs no Tasks.
    const previous = await call({ ...before, ...(across && grouping) }).catch(
      () => undefined
    )
    return { ...usage, before: previous }
  }
}

function incomplete(read: UsageRead): boolean {
  return read.read_at === null || read.problems.length > 0
}

export function unpriced(total: Pick<Sum, "requests" | "unpriced">): boolean {
  return total.unpriced > 0 && total.unpriced === total.requests
}

/** A comparison needs the same, fully read sources on both sides.
 * Missing prices affect Cost only. */
export function comparison(usage: Counted, total: Sum, measure: Measure) {
  const previous = usage.before
  if (!previous?.reading || !usage.reading || usage.missing?.length)
    return undefined
  if (usage.counting || previous.counting) return undefined
  if (measure === COST && usage.mixedPrices) return undefined
  const [now, then] = [usage.reads, previous.reads]
  if (!now.length || now.length !== then.length) return undefined
  if ([...now, ...then].some(incomplete)) return undefined
  const before = totalOf(distinct(previous.rows))
  if (measure === COST && (before.unpriced || total.unpriced)) return undefined
  return deltaOf(measure(total), measure(before))
}

/** A line of a Harness's section: an account of `limitGroups`, or one
 * that spent and is off or gone. */
export type Line = {
  entry: Entry
  total: Sum
  amount: string
  /** Whether `amount` is a value, not a word in place of one. */
  valued: boolean
}

/** The colour of a Harness, the same on the page and in the bar's popover
 * whichever others stand beside it. One Banda does not count is grey. */
export const colourOf = (id: string): string =>
  COLOURS[id] ?? "var(--muted-foreground)"
const COLOURS: Record<string, string> = {
  claude: "var(--account-claude)",
  codex: "var(--chart-1)",
  antigravity: "var(--chart-2)",
  grok: "var(--chart-3)",
}

/** One entry of the accounts that spent and no section has. */
const spentOnly = ({ id, name, kind }: Account): Entry => ({
  id,
  name,
  harness: kind ?? GONE,
  aliases: [],
  missing: kind ? "Off" : "Removed",
})
const GONE = "gone"

/** The page: one set of counted rows drives the sum, the chart, each
 * account and where it went. A failed journal with no rows and a request
 * without a price have no value; a journal read and empty is a zero.
 * `same` says which entries are one login (`limitsAcross`). */
export function pageOf(
  usage: Counted | undefined,
  groups: readonly Group[],
  accounts: readonly Account[],
  same: ReadonlyMap<string, readonly string[]>,
  kind: "tokens" | "cost"
) {
  const cost = kind === "cost"
  const measure = cost ? COST : TOKENS
  const write = cost ? dollars : count
  const say = (sum: Sum) => (cost ? costWords(sum) : count(TOKENS(sum)))
  // Prompts come in rows of their own, with no request.
  const counted = usage ? distinct(usage.rows) : []
  const rows = counted.filter((r) => r.total.requests)
  const total = totalOf(counted)
  const issues = usage?.reads.filter(incomplete) ?? []
  const reads = new Set(usage?.reads.map((r) => r.harness))

  // Every entry that spent has a line, also one the limits do not name.
  const all = groups.map((group) => ({
    ...group,
    accounts: [...group.accounts],
  }))
  const idsOf = (id: string) => same.get(id) ?? [id]
  const placed = new Set(
    all.flatMap((g) => g.accounts.flatMap((a) => idsOf(a.id)))
  )
  const spentOf = spentBy(counted)
  const spent = new Set(rows.map((row) => row.harness))
  for (const account of accounts) {
    if (placed.has(account.id) || !spent.has(account.id)) continue
    const entry = spentOnly(account)
    const group = all.find((g) => g.id === entry.harness)
    if (group) group.accounts.push(entry)
    else
      all.push({
        id: entry.harness,
        title: account.harness ?? "Removed accounts",
        accounts: [entry],
        window: undefined,
        plan: undefined,
        out: undefined,
      })
  }

  const every = all.map((group) => {
    const lines = group.accounts.map((entry): Line => {
      const ids = idsOf(entry.id)
      const total = spentOf(ids)
      const unread = issues.some((r) => ids.includes(r.harness))
      const counts = total.requests > 0 || ids.some((id) => reads.has(id))
      const word = !usage
        ? ""
        : !counts
          ? "not counted"
          : !total.requests && unread
            ? "—"
            : cost && unpriced(total)
              ? "Unpriced"
              : undefined
      return {
        entry,
        total,
        amount: word ?? say(total),
        valued: word === undefined,
      }
    })
    const ids = group.accounts.flatMap((a) => idsOf(a.id))
    const outside = spentOf(ids, "outside")
    const sum = plus(spentOf(ids), outside)
    return {
      ...group,
      ids,
      colour: colourOf(group.id),
      lines,
      charted: sum.requests > 0 && !(cost && unpriced(sum)),
      ...(outside.requests && { outside: say(outside) }),
      ...(sum.requests && { amount: say(sum) }),
    }
  })
  // One with no limit and no count has nothing to say: last.
  const says = (s: (typeof every)[number]) =>
    s.amount !== undefined ||
    s.lines.some(({ entry }) => entry.limits?.windows.length)
  const sections = [...every.filter(says), ...every.filter((s) => !says(s))]
  const keys = new Map<string, string>()
  const series = sections.flatMap(({ id, ids, title, colour, charted }, at) => {
    if (!charted) return []
    for (const one of ids) keys.set(one, `h${at}`)
    return [{ id, key: `h${at}`, name: title, colour }]
  })
  return {
    sections,
    rows,
    total,
    issues,
    measure,
    say,
    write,
    amount: say(total),
    delta: usage && comparison(usage, total, measure),
    partial:
      !!usage?.missing?.length ||
      issues.length > 0 ||
      (cost && total.unpriced > 0),
    series,
    days: usage ? daysOf(rows, keys, measure, usage.since, usage.until) : [],
  }
}

/** What "Where it went" can say it by. */
export type By = "task" | "model" | "machine"

/** One line of "Where it went": a Task by its newest row, which names it
 * where it is now, or a name. */
export type Part = {
  key: string
  name?: string
  row: UsageRow
  total: Sum
  value: number
  share: number
}

/** No Task has this ID. */
const OUTSIDE = ""

/** Where it went, the largest first, and what ran outside Banda last. */
export function whereOf(
  rows: readonly UsageRow[],
  by: By,
  measure: Measure,
  machineOf: (row: UsageRow) => string
): Part[] {
  const parts = new Map<string, Part>()
  for (const row of rows) {
    const [key, name] =
      by === "model"
        ? [row.model, row.model]
        : by === "machine"
          ? [machineOf(row), machineOf(row)]
          : !row.task
            ? [OUTSIDE, "Outside Banda"]
            : row.task.id
              ? [row.task.id, undefined]
              : ["banda", "Banda, for no Task"]
    const part = parts.get(key)
    if (part) {
      part.total = plus(part.total, row.total)
      if (row.day > part.row.day) part.row = row
    } else
      parts.set(key, { key, name, row, total: row.total, value: 0, share: 0 })
  }
  const all = measure(totalOf(rows))
  for (const part of parts.values()) {
    part.value = measure(part.total)
    part.share = all > 0 ? part.value / all : 0
  }
  return [...parts.values()].sort(
    (a, b) =>
      Number(a.key === OUTSIDE) - Number(b.key === OUTSIDE) ||
      b.value - a.value ||
      a.key.localeCompare(b.key)
  )
}
/** The first `most` lines, and the rest as one; what ran outside Banda
 * apart. One more line is shown rather than folded alone. */
export function folded(parts: readonly Part[], most: number) {
  const inside = parts.filter((p) => p.key !== OUTSIDE)
  const outside = parts.find((p) => p.key === OUTSIDE)
  if (inside.length <= most + 1) return { shown: inside, outside }
  const rest = inside.slice(most)
  return {
    shown: inside.slice(0, most),
    rest: {
      count: rest.length,
      total: totalOf(rest),
      share: rest.reduce((sum, p) => sum + p.share, 0),
    },
    outside,
  }
}

/** The widget reads the engine's default interval, a rolling day. */
export function lastDayWords(usage: Counted | undefined): string | undefined {
  if (!usage?.reading) return undefined
  const tokens = TOKENS(usage.total)
  if (!tokens) return undefined
  const none = unpriced(usage.total)
  const spent = none
    ? `${count(tokens)} ${unit(tokens, "token")}`
    : dollars(usage.total.cost_usd)
  const partial =
    usage.counting ||
    !!usage.missing?.length ||
    usage.reads.some(incomplete) ||
    (usage.total.unpriced > 0 && !none)
  // At least that much, while some is not counted yet.
  return `${spent}${partial ? "+" : ""} in the last 24h${none ? ", unpriced" : ""}`
}
