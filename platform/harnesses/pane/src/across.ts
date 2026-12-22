/** One interval across machines (ADR 0212). Each engine prices its own
 * records. Ask for individual rows only where journals can overlap. */
import type { Engine } from "@banda/contract"
import type { UsageNow, UsageRow } from "@banda/contract/harnesses"
import type { WidgetMachine } from "@banda/ui/module"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import { problem } from "@banda/ui/lib/words"
import { type Counted, distinct, spanOf, totalOf } from "./usage"

export type Machine = {
  key: string
  name: string
  engine: Engine
  away: boolean
}

export function machinesOf(engine: Engine, others: readonly WidgetMachine[]) {
  return [
    {
      key: "",
      name: THIS_COMPUTER[0]!.toUpperCase() + THIS_COMPUTER.slice(1),
      engine,
      away: false,
    },
    ...others.map(({ name, named, engine, away }) => ({
      key: name,
      name: named.name,
      engine,
      away,
    })),
  ]
}

/** The local Account ID can be the same on two unrelated machines. */
export function idOn(machine: Machine, id: string) {
  return JSON.stringify([machine.key, id])
}

export type Journal = { machine: Machine; usage: Counted }

function overlaps(journals: Journal[]) {
  const sources = new Map<string, string>()
  const repeated = new Set<string>()
  for (const { machine, usage } of journals) {
    for (const { session, harness } of usage.rows) {
      if (!session) continue
      const id = idOn(machine, harness)
      if (sources.has(session) && sources.get(session) !== id)
        repeated.add(session)
      sources.set(session, id)
    }
  }
  return repeated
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
  const whole = usage.rows.filter((row) => !keys.has(row.session!))
  const rows = [...whole, ...detail.rows]
  // A scan or a change of sources between reads must not turn a missing
  // session into zero or add new records to an older snapshot.
  const counted = totalOf(rows)
  if (
    counted.requests !== usage.total.requests ||
    counted.prompts !== usage.total.prompts ||
    counted.unpriced !== usage.total.unpriced ||
    counted.tokens.input !== usage.total.tokens.input ||
    counted.tokens.output !== usage.total.tokens.output ||
    counted.tokens.cache_read !== usage.total.tokens.cache_read ||
    counted.tokens.cache_write !== usage.total.tokens.cache_write
  )
    return "Journals changed during the read"
  return rows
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

export async function lastDay(
  engine: Engine,
  others: readonly WidgetMachine[],
  now: number
) {
  if (!others.length) return engine.call("harnesses.usage", {})
  const { since, until } = spanOf("24h", now)
  const missing: string[] = []
  const sources = await Promise.all(
    machinesOf(engine, others).map(async (machine) => {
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
