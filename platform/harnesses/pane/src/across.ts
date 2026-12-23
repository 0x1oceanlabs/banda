/** One interval across machines (ADR 0213). Each engine prices its own
 * records. Ask for individual rows only where journals can overlap. */
import type { Engine } from "@banda/contract"
import type { UsageNow, UsageRow } from "@banda/contract/harnesses"
import type { WidgetMachine } from "@banda/ui/module"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import { problem } from "@banda/ui/lib/words"
import { type Counted, type Period, distinct, spanOf, totalOf } from "./usage"

export type Machine = {
  key: string
  name: string
  engine: Engine
  away: boolean
}

export function machinesOf(
  engine: Engine,
  others: readonly WidgetMachine[],
  away: boolean
): Machine[] {
  return [
    {
      key: "",
      name: THIS_COMPUTER[0]!.toUpperCase() + THIS_COMPUTER.slice(1),
      engine,
      away,
    },
    ...others.map(({ name, named, engine, away }) => ({
      key: name,
      name: named.name,
      engine,
      away,
    })),
  ]
}

/** The engine rejects an interval ending in its future. Give every
 * journal the same cutoff, allowing for the slowest reachable clock and
 * the uncertainty of its last round trip. */
export function commonUntil(machines: readonly Machine[], now: number) {
  let skew = 0
  for (const { engine, away } of machines) {
    if (!away && engine.offset !== undefined)
      skew = Math.min(skew, engine.offset - (engine.roundTrip ?? 0) / 2)
  }
  return Math.floor(now + skew)
}

/** The local Account ID can be the same on two unrelated machines. */
export function idOn(machine: Machine, id: string) {
  return JSON.stringify([machine.key, id])
}

/** The machine's key and the local Account ID an `idOn` is of. */
export function ofId(id: string) {
  return JSON.parse(id) as [machine: string, local: string]
}
export const localOf = (id: string) => ofId(id)[1]

export type Journal = { machine: Machine; usage: Counted }

function overlaps(journals: Journal[]) {
  const sources = new Map<string, UsageRow & { machine: string }>()
  const repeated = new Set<string>()
  for (const { machine, usage } of journals) {
    if (!usage.reading) continue
    for (const row of usage.rows) {
      if (!row.session) continue
      const last = sources.get(row.session)
      // On one machine a session Banda ran can be several accounts', and
      // its engine counts a copy once. One from before ADR 0216 does not,
      // nor says a Task.
      if (
        last &&
        (last.machine !== machine.key ||
          (last.harness !== row.harness && !(last.task && row.task)))
      )
        repeated.add(row.session)
      sources.set(row.session, { ...row, machine: machine.key })
    }
  }
  return repeated
}

// Between the index and its detail read, a source may change hands
// without changing one counter. Match the original groups, including the
// account that owns each. Floating-point addition may change order.
function sameGroups(index: UsageRow[], detail: UsageRow[]) {
  const key = (row: UsageRow) =>
    JSON.stringify([
      row.session,
      row.harness,
      row.outside,
      row.task,
      row.day,
      row.model,
    ])
  const groups = new Map<string, UsageRow[]>()
  for (const row of detail) {
    const id = key(row)
    const group = groups.get(id)
    if (group) group.push(row)
    else groups.set(id, [row])
  }
  if (groups.size !== index.length) return false
  for (const row of index) {
    const rows = groups.get(key(row))
    if (!rows) return false
    const a = row.total
    const b = totalOf(rows)
    if (
      a.requests !== b.requests ||
      a.prompts !== b.prompts ||
      a.unpriced !== b.unpriced ||
      a.tokens.input !== b.tokens.input ||
      a.tokens.output !== b.tokens.output ||
      a.tokens.cache_read !== b.tokens.cache_read ||
      a.tokens.cache_write !== b.tokens.cache_write ||
      Math.abs(a.cost_usd - b.cost_usd) > 1e-9 * Math.max(1, a.cost_usd)
    )
      return false
  }
  return true
}

/** Two machines can have a common prefix and then each continue it.
 * Replacing the whole session by the larger copy would lose one tail. */
async function records({ machine, usage }: Journal, shared: Set<string>) {
  const keys = new Set<string>()
  for (const row of usage.rows) {
    if (!row.session) return "Update Banda to combine journals"
    if (shared.has(row.session)) keys.add(row.session)
  }
  if (!keys.size) return usage.rows
  const { since, until } = usage
  const detail = await machine.engine.call("harnesses.usage", {
    since,
    until,
    split_sessions: [...keys],
  })
  if (
    !detail.reading ||
    detail.since !== since ||
    detail.until !== until ||
    detail.price_revision !== usage.price_revision ||
    detail.rows.some(
      (row) => !row.record || !row.session || !keys.has(row.session)
    )
  ) {
    return "Could not verify journal copies"
  }
  const selected = (row: UsageRow) => keys.has(row.session!)
  if (!sameGroups(usage.rows.filter(selected), detail.rows))
    return "Journals changed during the read"
  return [...usage.rows.filter((row) => !selected(row)), ...detail.rows]
}

async function together(journals: Journal[], absent: string[]) {
  const shared = overlaps(journals)
  const answers = await Promise.all(
    journals.map(async (journal) => {
      const { machine, usage } = journal
      try {
        const rows = usage.reading
          ? await records(journal, shared)
          : "Usage reading is off"
        return typeof rows === "string"
          ? machine.name + " · " + rows
          : { machine, usage, rows }
      } catch (error) {
        return machine.name + " · " + problem(error)
      }
    })
  )
  const missing = [...absent]
  const rows: UsageRow[] = []
  const reads: UsageNow["reads"] = []
  const prices = new Set<string>()
  let first: UsageNow | undefined
  for (const answer of answers) {
    if (typeof answer === "string") {
      missing.push(answer)
      continue
    }
    const { machine, usage } = answer
    first ??= usage
    prices.add(usage.price_revision)
    for (const row of answer.rows)
      rows.push({ ...row, harness: idOn(machine, row.harness) })
    for (const read of usage.reads)
      reads.push({
        ...read,
        harness: idOn(machine, read.harness),
        name: read.name + " · " + machine.name,
      })
  }
  if (!first) return { missing }
  const unique = distinct(rows)
  const usage: Counted = {
    at: first.at,
    reading: true,
    counting: answers.some(
      (answer) => typeof answer !== "string" && answer.usage.counting
    ),
    since: first.since,
    until: first.until,
    price_revision: first.price_revision,
    mixedPrices: prices.size > 1,
    rows,
    reads,
    missing,
    total: {
      ...totalOf(unique),
      sessions: new Set(unique.map((row) => row.session)).size,
    },
  }
  return { usage, missing }
}

/** Compare like periods only when every machine answered both. The
 * popover asks for just the rolling day and uses the same join. */
export async function combine(journals: Journal[], missing: string[]) {
  const current = await together(journals, missing)
  if (!current.usage || current.missing.length) return current
  const previous = journals.flatMap(({ machine, usage }) =>
    usage.before ? [{ machine, usage: usage.before }] : []
  )
  if (previous.length === journals.length) {
    const before = await together(previous, [])
    if (!before.missing.length && before.usage) {
      current.usage.before = before.usage
      current.usage.mixedPrices ||=
        before.usage.mixedPrices ||
        before.usage.price_revision !== current.usage.price_revision
    }
  }
  return current
}

/** What the bar's popover counts, over all machines. */
export async function lastOf(
  period: Period,
  engine: Engine,
  others: readonly WidgetMachine[],
  now: number,
  hereAway = false
) {
  const machines = machinesOf(engine, others, hereAway)
  const { since, until } = spanOf(period, commonUntil(machines, now))
  if (!others.length)
    return hereAway
      ? undefined
      : engine.call("harnesses.usage", { since, until })
  const missing: string[] = []
  const sources = await Promise.all(
    machines.map(async (machine) => {
      if (!machine.away) {
        try {
          const usage = await machine.engine.call("harnesses.usage", {
            since,
            until,
            split_sessions: [],
          })
          return [{ machine, usage }]
        } catch {
          // The small popover marks a partial read. Usage gives the reason.
        }
      }
      missing.push(machine.name)
      return []
    })
  )
  return (await combine(sources.flat(), missing)).usage
}
