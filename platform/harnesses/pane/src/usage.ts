/**
 * The Usage Pane's numbers (ADR 0055, decision 4): the engine's rows, by
 * UTC day, Harness entry and model, summed by account, by day and by
 * model, for the accounts the Person left on.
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
import { emblemColour } from "@banda/ui/components/emblem"
import { DAY } from "@banda/ui/lib/words"

/** A Harness entry, as the Pane names and colours it. */
export type Account = {
  /** The entry's ID, which the rows and the limits name. */
  id: string
  /** The entry's name in harnesses.toml: `Work`. */
  name: string
  /** The Harness it runs, as its machine titles it: `Claude Code`. None
   * when the machine gives no title. */
  harness?: string
  /** Its emblem's colour, as CSS (ADR 0093, decision 3): the same in the
   * charts as on the chip and in the picker. */
  colour: string
  /** Present when the chart names journals on more than one machine. */
  machine?: string
  /** The key a chart's row keeps its value under. */
  key: string
}

/** The entries an answer is of: those whose journals are read, then any
 * whose usage it still has, as one turned off or gone. */
export function entriesOf(usage: UsageNow): Set<string> {
  return new Set([...usage.reads, ...usage.rows].map((one) => one.harness))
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
  list.forEach((view, place) => {
    if (!wanted.delete(view.id)) return
    accounts.push({
      id: view.id,
      name: view.name,
      harness: answer?.harnesses.find((one) => one.id === view.harness)?.title,
      colour: emblemColour(view),
      key: `a${place}`,
    })
  })
  let place = list.length
  for (const id of wanted) {
    // One the list no longer has: the text's colour, as an emblem's own.
    accounts.push({
      id,
      name: id,
      colour: "var(--account-own)",
      key: `a${place}`,
    })
    place++
  }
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
type Sum = Omit<UsageTotal, "sessions">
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
        row.total.unpriced < last.total.unpriced)
    ) {
      found.set(row.record, row)
    }
  }
  return whole.concat([...found.values()])
}

/** The rows of the accounts that are on. */
export function rowsOn(
  rows: readonly UsageRow[],
  on: ReadonlySet<string>
): UsageRow[] {
  return distinct(rows.filter((row) => on.has(row.harness)))
}

/** Every row summed. */
export function totalOf(rows: readonly UsageRow[]): Sum {
  return rows.reduce((sum, row) => plus(sum, row.total), ZERO)
}

/** How much of what was read came from the cache; none before any read. */
export function hitRate(tokens: UsageTokens): number | undefined {
  const read = tokens.input + tokens.cache_read
  return read > 0 ? tokens.cache_read / read : undefined
}

/** One day of a chart: its UTC midnight, and each account's value under
 * its key. */
export type Day = { day: number } & { [key: string]: number | null }

/** The UTC midnight of the day `at` is in. */
export const dayOf = (at: number): number => Math.floor(at / DAY) * DAY

/**
 * Each UTC day from `since` to `until`, an empty one too, with each
 * account's value: a chart stacks them.
 */
export function daysOf(
  rows: readonly UsageRow[],
  accounts: readonly Account[],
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
  const keys = new Map(accounts.map((a) => [a.id, a.key]))
  for (const row of rows) {
    const day = at.get(row.day)
    const key = keys.get(row.harness)
    if (!day || !key || !row.total.requests) continue
    // A day with only unknown prices is a gap. A known cost, including
    // an explicit zero, takes precedence in either row order.
    if (measure === COST && unpriced(row.total)) day[key] ??= null
    else day[key] = (day[key] ?? 0) + measure(row.total)
  }
  for (const day of days) {
    for (const account of accounts) {
      if (!(account.key in day)) day[account.key] = 0
    }
  }
  return days
}

/** An account's sum, and its share of every account's. */
export type ByAccount = {
  account: Account
  total: Sum
  value: number
  share: number
}

/** Each account's sum, in the order of harnesses.toml. */
export function byAccount(
  rows: readonly UsageRow[],
  accounts: readonly Account[],
  measure: Measure
): ByAccount[] {
  const sums = accounts.map((account) => {
    const total = totalOf(rows.filter((row) => row.harness === account.id))
    return { account, total, value: measure(total) }
  })
  const all = sums.reduce((sum, each) => sum + each.value, 0)
  return sums.map((each) => ({
    ...each,
    share: all > 0 ? each.value / all : 0,
  }))
}

/** A model's sum, and the accounts that used it. */
export type ByModel = {
  model: string
  value: number
  requests: number
  unpriced: number
  accounts: Account[]
}

/** Each model's sum, the largest first. */
export function byModel(
  rows: readonly UsageRow[],
  accounts: readonly Account[],
  measure: Measure
): ByModel[] {
  const models = new Map<string, { total: Sum; ids: Set<string> }>()
  for (const row of rows) {
    if (!row.total.requests) continue
    const model = models.get(row.model) ?? { total: ZERO, ids: new Set() }
    model.total = plus(model.total, row.total)
    model.ids.add(row.harness)
    models.set(row.model, model)
  }
  return [...models]
    .map(([model, { total, ids }]) => ({
      model,
      value: measure(total),
      requests: total.requests,
      unpriced: total.unpriced,
      accounts: accounts.filter((a) => ids.has(a.id)),
    }))
    .sort((a, b) => b.value - a.value || a.model.localeCompare(b.model))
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

/** A period of the Cost and Tokens tabs. */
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

/** Dollars, to the cent below 10 and in thousands above 1000. */
export function dollars(value: number): string {
  if (value > 0 && value < 0.005) return "<$0.01"
  if (value >= 1000) return `$${(value / 1000).toFixed(2)}k`
  return `$${value.toFixed(value < 10 ? 2 : 0)}`
}

/** A count of tokens in short: `840`, `12k`, `3.4M`, `1.2B`. */
export function count(value: number): string {
  if (value >= 1e9) return `${(value / 1e9).toFixed(1)}B`
  if (value >= 1e6) return `${(value / 1e6).toFixed(1)}M`
  if (value >= 1e3) return `${Math.round(value / 1e3)}k`
  return `${Math.round(value)}`
}

export function unit(value: number, word: "token" | "prompt" | "request") {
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
  const grouping = across ? { split_sessions: [] } : {}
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
    const previous = await call({ ...before, ...grouping }).catch(
      () => undefined
    )
    return { ...usage, before: previous }
  }
}

/** A change of sources can remove the last account left on. */
export function selected(
  accounts: readonly Account[],
  off: ReadonlySet<string>
) {
  const ids = accounts.map((a) => a.id)
  const on = ids.filter((id) => !off.has(id))
  return new Set(on.length ? on : ids)
}

function incomplete(read: UsageRead): boolean {
  return read.read_at === null || read.problems.length > 0
}

export function unpriced(total: Pick<Sum, "requests" | "unpriced">): boolean {
  return total.unpriced > 0 && total.unpriced === total.requests
}

/** A comparison needs the same, fully read sources on both sides.
 * Missing prices affect Cost only. */
export function comparison(
  usage: Counted,
  on: ReadonlySet<string>,
  total: Sum,
  measure: Measure
) {
  const previous = usage.before
  if (!previous?.reading || !usage.reading || usage.missing?.length)
    return undefined
  if (usage.counting || previous.counting) return undefined
  if (measure === COST && usage.mixedPrices) return undefined
  const readsOf = (period: { reads: UsageRead[] }) =>
    period.reads.filter((r) => on.has(r.harness))
  const [now, then] = [readsOf(usage), readsOf(previous)]
  if (!now.length || now.length !== then.length) return undefined
  if ([...now, ...then].some(incomplete)) return undefined
  // What an account now gone spent has no place among those shown.
  const shown = entriesOf(usage)
  const whole = [...shown].every((id) => on.has(id))
  if (whole && previous.rows.some((row) => !shown.has(row.harness)))
    return undefined
  const before = totalOf(rowsOn(previous.rows, on))
  if (measure === COST && (before.unpriced || total.unpriced)) return undefined
  return deltaOf(measure(total), measure(before))
}

/** One selection drives the total, chart, comparison and both tables.
 * A failed journal with no rows and a request without a price have no
 * value to plot. Valid, empty journals still have a real zero. */
export function breakdown(
  usage: Counted,
  accounts: readonly Account[],
  kind: "tokens" | "cost"
) {
  const cost = kind === "cost"
  const measure = cost ? COST : TOKENS
  const write = cost ? dollars : count
  const on = new Set(accounts.map((a) => a.id))
  const included = usage.rows.filter((row) => on.has(row.harness))
  const rows = distinct(included)
  const total = totalOf(rows)
  const repeated =
    included.reduce((n, row) => n + row.total.requests, 0) - total.requests
  const value = measure(total)
  const issues = usage.reads.filter((r) => on.has(r.harness) && incomplete(r))
  const partial =
    !!usage.missing?.length || issues.length > 0 || (cost && total.unpriced > 0)
  const unknown = cost && unpriced(total)
  const amounts = byAccount(rows, accounts, measure).map((part) => {
    const { account, total } = part
    const blank =
      !total.requests && issues.some((r) => r.harness === account.id)
    const missingPrice = cost && unpriced(total)
    return {
      ...part,
      blank,
      amount: blank ? "—" : missingPrice ? "Unpriced" : write(part.value),
      chart: !blank && !missingPrice,
    }
  })
  const chartAccounts = amounts.filter((a) => a.chart).map((a) => a.account)
  const models = byModel(rows, accounts, measure).map((model) => ({
    ...model,
    amount: cost && unpriced(model) ? "Unpriced" : write(model.value),
  }))
  return {
    total,
    repeated,
    issues,
    partial,
    unknown,
    amounts,
    models,
    write,
    chartAccounts,
    amount: unknown ? "Unpriced" : write(value),
    delta: comparison(usage, on, total, measure),
    shares: !partial && value > 0,
    days: daysOf(rows, chartAccounts, measure, usage.since, usage.until),
  }
}

/** The widget reads the engine's default interval, a rolling day. */
export function lastDayWords(usage: Counted | undefined): string | undefined {
  if (!usage?.reading) return undefined
  const tokens = TOKENS(usage.total)
  if (!tokens) return undefined
  const cost = unpriced(usage.total)
    ? "Unpriced"
    : dollars(usage.total.cost_usd)
  const partial =
    usage.counting ||
    !!usage.missing?.length ||
    usage.reads.some(incomplete) ||
    (usage.total.unpriced > 0 && !unpriced(usage.total))
  return `Last 24h · ${count(tokens)} ${unit(tokens, "token")} · ${cost}${partial ? " · Partial" : ""}`
}
