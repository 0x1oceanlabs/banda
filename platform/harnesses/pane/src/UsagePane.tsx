/**
 * Usage, one page (ADR 0216, decision 4): the sum of a period, its days
 * by Harness, each Harness's accounts with their limits and what they
 * spent, and where it went. It opens on all machines (ADR 0213); a pick
 * in the Sheet keeps the page on one machine until the Person picks
 * another. The limits stand at once, and the sums join them.
 */
import { PaneHeader } from "@banda/ui/components/pane-header"
import { Segment, Segments } from "@banda/ui/components/segments"
import { useNow } from "@banda/ui/hooks/use-now"
import { MINUTE, fullDate } from "@banda/ui/lib/words"
import { definePane, type PaneProps } from "@banda/ui/pane"
import { GaugeIcon } from "lucide-react"
import { lazy, Suspense, useMemo } from "react"
import { AccountLine, Fact } from "./AccountLine"
import { type Machine, localOf } from "./across"
import { limitGroups, outWords, readAge } from "./limits"
import { Dot, Quiet } from "./parts"
import { useReadings } from "./readings"
import {
  type By,
  type Counted,
  type Period,
  PERIODS,
  changeWords,
  count,
  dollars,
  hitRate,
  pageOf,
  tokensOf,
  unit,
  unpriced,
} from "./usage"
import { Where } from "./Where"

export type UsageArgs = {
  measure: "cost" | "tokens"
  period: Period
  by: By
  /** The selected Host scope. None for all machines (ADR 0213). */
  machine?: string
}

const START: UsageArgs = { measure: "cost", period: "7d", by: "task" }

export const usagePane = definePane<UsageArgs>({
  kind: "harnesses.usage",
  name: "Usage",
  title: () => "Usage",
  icon: GaugeIcon,
  sheet: true,
  across: true,
  // It reaches its machine through the API alone: another machine's
  // Usage is that machine's own journals, counted there.
  elsewhere: true,
  start: START,
  header: false,
  // One Usage per Project: another period is the same Pane.
  identity: () => "usage",
  Pane: UsagePane,
})

/** The chart loads with the page, not with the window. */
const DaysChart = lazy(() =>
  import("./DaysChart").then(({ DaysChart }) => ({ default: DaysChart }))
)

const LENGTHS: Record<Period, string> = {
  "24h": "24 hours",
  "7d": "7 days",
  "30d": "30 days",
  "90d": "90 days",
}

function UsagePane({
  engine,
  machines,
  args,
  update,
  close,
}: PaneProps<UsageArgs>) {
  const { measure: kind, period, by } = { ...START, ...args }
  const set = (change: Partial<UsageArgs>) =>
    update({ ...START, ...args, ...change })
  const now = useNow(MINUTE)
  const { observers, limits, usage, accounts, homes, away, missing } =
    useReadings(engine, machines, period, now, args.machine)
  const meters = limits.live.state === "ready" ? limits.live.view : undefined
  const counted =
    usage.state === "ready" && usage.view.reading ? usage.view : undefined
  const groups = useMemo(
    () =>
      limitGroups(
        limits.list,
        meters?.limits ?? [],
        now,
        limits.origins && localOf
      ),
    [limits, meters, now]
  )
  const page = useMemo(
    () => pageOf(counted, groups, accounts, limits.same, kind),
    [counted, groups, accounts, limits, kind]
  )
  const { sections } = page
  return (
    <div className="@container/usage flex h-full min-h-0 flex-col">
      {observers}
      <PaneHeader title="Usage" icon={usagePane.icon} onClose={close}>
        <span className="shrink-0 font-medium">Usage</span>
      </PaneHeader>
      <div className="min-h-0 flex-1 overflow-y-auto p-4 text-ui @md/usage:p-5">
        <div className="mx-auto max-w-3xl">
          <div className="mb-4 flex flex-wrap justify-end gap-2">
            <Segments aria-label="Measure">
              {(["cost", "tokens"] as const).map((one) => (
                <Segment
                  key={one}
                  checked={kind === one}
                  onClick={() => set({ measure: one })}
                >
                  {one === "cost" ? "Cost" : "Tokens"}
                </Segment>
              ))}
            </Segments>
            <Segments aria-label="Period">
              {PERIODS.map((one) => (
                <Segment
                  key={one}
                  checked={period === one}
                  onClick={() => set({ period: one })}
                >
                  {one}
                </Segment>
              ))}
            </Segments>
          </div>
          {missing.length > 0 && (
            <p
              role="status"
              className="mb-3 text-meta wrap-anywhere text-warning"
            >
              {!!machines?.length && "Partial · "}
              {missing.join(" · ")}
            </p>
          )}
          {counted ? (
            <Sum page={page} usage={counted} kind={kind} period={period} />
          ) : usage.state === "refused" ? (
            <Quiet>{usage.refusal.message}</Quiet>
          ) : usage.state === "ready" ? (
            <Quiet>
              Usage reading is off in <code>harnesses.toml</code> under{" "}
              <code>[usage]</code>.
            </Quiet>
          ) : away ? (
            <Quiet>No reading for this view while the machine is away.</Quiet>
          ) : (
            !missing.length && <Quiet>Counting usage…</Quiet>
          )}
          {limits.live.state === "refused" && (
            <Quiet>{limits.live.refusal.message}</Quiet>
          )}
          {sections.map((section) => (
            <Harness
              key={section.id}
              section={section}
              warnings={limits.warnings}
              warn={meters?.warn ?? 80}
              origins={limits.origins}
              now={now}
            />
          ))}
          {meters && !sections.length && (
            <Quiet>No accounts. Check which are on in Settings → Agents.</Quiet>
          )}
          {page.rows.length > 0 && (
            <Where
              page={page}
              homes={homes}
              by={by}
              onBy={(by) => set({ by })}
            />
          )}
          {counted && (
            <Foot
              usage={counted}
              issues={page.issues}
              homes={homes}
              cost={kind === "cost"}
              now={now}
            />
          )}
        </div>
      </div>
    </div>
  )
}

type Page = ReturnType<typeof pageOf>

/** The sum, how it compares, and the days. */
function Sum({
  page,
  usage,
  kind,
  period,
}: {
  page: Page
  usage: Counted
  kind: UsageArgs["measure"]
  period: Period
}) {
  const { total, amount, delta, partial } = page
  const cost = kind === "cost"
  if (!total.requests)
    return (
      <Quiet>
        No requests counted in the last {LENGTHS[period]}.
        {usage.counting && " Still counting journals…"}
      </Quiet>
    )
  const tokens = tokensOf(total.tokens)
  const hit = hitRate(total.tokens)
  const { input, cache_read, cache_write, output } = total.tokens
  const parts = `Input ${count(input)} · Cache read ${count(cache_read)} · Cache write ${count(cache_write)} · Output ${count(output)}`
  return (
    <>
      <div className="flex flex-wrap items-baseline gap-x-3.5 gap-y-1">
        <div className="text-figure leading-none font-semibold tracking-tight tabular-nums">
          {amount}
        </div>
        <div className="text-meta text-muted-foreground tabular-nums">
          {cost ? (
            <>
              at API prices, not billed ·{" "}
              <span title={parts}>
                {count(tokens)} {unit(tokens, "token")}
              </span>
            </>
          ) : (
            <span title={parts}>
              {unit(tokens, "token")}
              {hit !== undefined &&
                `, ${Math.round(hit * 100)}% read from cache`}
              {!unpriced(total) &&
                ` · ${dollars(total.cost_usd)} at API prices`}
            </span>
          )}
          {usage.counting && <span> · Still counting journals…</span>}
          {cost && total.unpriced > 0 && (
            <span className="text-warning">
              {" "}
              · {total.unpriced.toLocaleString("en")}{" "}
              {unit(total.unpriced, "request")} with no price
            </span>
          )}
        </div>
        {delta !== undefined && usage.before && (
          <div
            className="ml-auto text-meta text-muted-foreground tabular-nums"
            title={`${fullDate(usage.before.since)} – ${fullDate(usage.before.until)}`}
          >
            {changeWords(delta)} on the {LENGTHS[period]} before
          </div>
        )}
      </div>
      {/* The engine keeps a day's sum: 24 hours have no chart. */}
      {period !== "24h" && page.series.length > 0 && (
        <Suspense fallback={<div className="mt-4 h-44 @md/usage:h-52" />}>
          <DaysChart
            days={page.days}
            partial={partial}
            series={page.series}
            until={usage.until}
            write={page.write}
          />
        </Suspense>
      )}
    </>
  )
}

function Harness({
  section,
  warnings,
  warn,
  origins,
  now,
}: {
  section: Page["sections"][number]
  /** On all machines, each account's machine has its own. */
  warnings?: ReadonlyMap<string, number>
  warn: number
  origins?: ReadonlyMap<string, string[]>
  now: number
}) {
  const { title, plan, colour, window, lines, amount, outside } = section
  const names = lines.map(({ entry }) => entry.name)
  const out = outWords(
    lines.flatMap(({ entry }) => entry.limits ?? []),
    now
  )
  return (
    <section aria-label={title} className="mt-4 border-t border-border pt-3.5">
      <h2 className="mb-1 flex items-baseline gap-2">
        <Dot colour={colour} />
        <span className="font-medium wrap-anywhere">{title}</span>
        <span className="text-meta wrap-anywhere text-muted-foreground">
          {[plan, window].filter(Boolean).join(" · ")}
        </span>
        {out && (
          <span className="text-meta text-destructive first-letter:uppercase">
            {out}
          </span>
        )}
        <span className="ml-auto font-medium tabular-nums">{amount}</span>
      </h2>
      {lines.map(({ entry, total, ...spent }) => (
        <AccountLine
          key={entry.id}
          entry={entry}
          group={section}
          machines={origins?.get(entry.id)}
          twice={names.filter((name) => name === entry.name).length > 1}
          now={now}
          warn={warnings?.get(entry.id) ?? warn}
          spent={spent}
          more={
            total.requests > 0 && (
              <Fact name="Counted">
                {total.prompts.toLocaleString("en")}{" "}
                {unit(total.prompts, "prompt")} ·{" "}
                {total.requests.toLocaleString("en")}{" "}
                {unit(total.requests, "request")} ·{" "}
                {count(tokensOf(total.tokens))} tokens
              </Fact>
            )
          }
        />
      ))}
      {outside && (
        <p
          className="flex min-h-8 items-center justify-between gap-2 text-muted-foreground tabular-nums"
          title="These accounts share a folder of journals, which does not say whose a session was."
        >
          <span>Outside Banda, account unknown</span>
          <span>{outside}</span>
        </p>
      )}
    </section>
  )
}

/** How fresh each machine's count is, and what stood in its way. */
function Foot({
  usage,
  issues,
  homes,
  cost,
  now,
}: {
  usage: Counted
  issues: Page["issues"]
  homes: ReadonlyMap<string, Machine>
  cost: boolean
  now: number
}) {
  const read = new Map<string, number>()
  for (const { harness, read_at } of usage.reads) {
    const name = homes.get(harness)?.name
    if (name !== undefined && read_at !== null)
      read.set(name, Math.max(read_at, read.get(name) ?? 0))
  }
  return (
    <footer className="mt-4 border-t border-border pt-3 text-meta text-muted-foreground">
      <div className="flex flex-wrap justify-between gap-x-4 gap-y-1">
        <span className="flex flex-wrap gap-x-4">
          {[...read].map(([name, at]) => (
            <span key={name} title={fullDate(at)}>
              {/* One alone is the machine picked above. */}
              {read.size > 1 ? `${name}, ` : "Read "}
              {readAge(at, now)}
            </span>
          ))}
        </span>
        <span title={`Price table ${usage.price_revision.slice(0, 7)}`}>
          Includes sessions outside Banda
        </span>
      </div>
      {cost && usage.mixedPrices && <p>Machines use different price tables.</p>}
      {issues.map((r) => (
        <p key={r.harness} className="mt-1 wrap-anywhere text-warning">
          {r.name} ·{" "}
          {r.problems.length
            ? [...new Set(r.problems)].join(" ")
            : "Awaiting the first read"}
        </p>
      ))}
    </footer>
  )
}
