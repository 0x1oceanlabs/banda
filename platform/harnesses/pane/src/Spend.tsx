/**
 * The Cost and Tokens tabs of the Usage Pane (ADR 0055, decision 4): the
 * sum, a chart of each day stacked by account, and the sums by account
 * and by model.
 */
import {
  type ChartConfig,
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
} from "@banda/ui/components/chart"
import { ChartAreaIcon, ChartColumnStackedIcon } from "lucide-react"
import {
  Area,
  AreaChart,
  Bar,
  BarChart,
  CartesianGrid,
  XAxis,
  YAxis,
} from "recharts"
import { Segment, Segments } from "@banda/ui/components/segments"
import { fullDate } from "@banda/ui/lib/words"
import { Dot, Quiet } from "./parts"
import {
  type Account,
  type Counted,
  type Period,
  type ByAccount,
  type Day,
  breakdown,
  count,
  changeWords,
  unit,
  unpriced,
  hitRate,
  tokensOf,
} from "./usage"

/** How the chart draws the days. */
export type Form = "area" | "bars"

/** An account as a row names it: `Work · Claude`. */
const nameOf = (a: Account) =>
  [a.name, a.harness !== a.name && a.harness?.split(" ")[0], a.machine]
    .filter(Boolean)
    .join(" · ")

/** A UTC day, as the chart's axis and tooltip name it. */
const dayWords = (day: number) =>
  new Date(day).toLocaleDateString("en", {
    month: "short",
    day: "numeric",
    timeZone: "UTC",
  })

export function Spend({
  usage,
  accounts,
  plans,
  kind,
  period,
  form,
  onForm,
}: {
  usage: Counted
  accounts: readonly Account[]
  plans: ReadonlyMap<string, string | undefined>
  kind: "cost" | "tokens"
  period: Period
  form: Form
  onForm: (form: Form) => void
}) {
  const cost = kind === "cost"
  const {
    total,
    repeated,
    amount,
    issues,
    partial,
    unknown,
    amounts,
    models,
    write,
    chartAccounts,
    delta,
    shares,
    days,
  } = breakdown(usage, accounts, kind)
  if (accounts.length === 0)
    return (
      <Quiet>
        {usage.missing
          ? "No journals to count on the available machines."
          : "No local journals to count on this machine."}
      </Quiet>
    )
  const notices = issues.map((r) => (
    <p key={r.harness} className="mb-2 text-meta wrap-anywhere text-warning">
      {r.name} ·{" "}
      {r.problems.length
        ? [...new Set(r.problems)].join(" ")
        : "Awaiting the first read"}
    </p>
  ))
  if (!total.requests)
    return (
      <>
        {notices}
        <Quiet>
          No requests counted in the{" "}
          {period === "24h"
            ? "last 24 hours"
            : `last ${period.slice(0, -1)} days`}
          .{usage.counting && " Still counting journals…"}
        </Quiet>
      </>
    )
  return (
    <div>
      {notices}
      <div className="flex flex-wrap items-baseline gap-x-3.5 gap-y-1">
        <div className="text-figure leading-none font-semibold tracking-tight tabular-nums">
          {amount}
        </div>
        <div className="text-meta text-muted-foreground">
          {cost
            ? "API estimate · excludes subscriptions"
            : unit(tokensOf(total.tokens), "token")}
          {usage.counting && <span> · Still counting journals…</span>}
          {issues.length > 0 && (
            <span className="text-warning"> · Partial read</span>
          )}
          {cost && total.unpriced > 0 && (
            <span className="text-warning">
              {" "}
              · {total.unpriced.toLocaleString("en")}{" "}
              {unit(total.unpriced, "request")} unpriced
            </span>
          )}
          {repeated > 0 && (
            <>
              {" "}
              ·{" "}
              <span>
                {count(repeated)} repeated {unit(repeated, "request")} counted
                once.
              </span>
            </>
          )}
        </div>
        {delta !== undefined && usage.before && (
          <div
            className="ml-auto text-meta text-muted-foreground tabular-nums"
            title={`${fullDate(usage.before.since)} – ${fullDate(usage.before.until)}`}
          >
            {changeWords(delta)} vs preceding period
          </div>
        )}
      </div>
      {!cost && <Split tokens={total.tokens} />}
      {!unknown && (
        <>
          <div className="mt-5 flex items-center justify-between gap-2 text-meta text-muted-foreground">
            <span>
              {period === "24h"
                ? "By account · last 24 hours"
                : `${cost ? "Cost" : "Tokens"} per day · UTC`}
              {partial && (cost ? " · Known costs only" : " · Partial read")}
            </span>
            {period !== "24h" && (
              <Segments aria-label="Chart">
                <Segment
                  checked={form === "area"}
                  title="Area"
                  aria-label="Area"
                  onClick={() => onForm("area")}
                  className="px-1.5"
                >
                  <ChartAreaIcon className="size-3.5" />
                </Segment>
                <Segment
                  checked={form === "bars"}
                  title="Bars"
                  aria-label="Bars"
                  onClick={() => onForm("bars")}
                  className="px-1.5"
                >
                  <ChartColumnStackedIcon className="size-3.5" />
                </Segment>
              </Segments>
            )}
          </div>
          {period === "24h" ? (
            <Shares shares={amounts} write={write} />
          ) : (
            <DaysChart
              days={days}
              partial={partial}
              accounts={chartAccounts}
              form={form}
              write={write}
              wide={period === "90d" || period === "30d"}
            />
          )}
        </>
      )}
      <div className="mt-5 grid grid-cols-1 gap-7 border-t border-border pt-5 @[40rem]/usage:grid-cols-2">
        <div>
          <p className="mb-2.5 text-meta text-muted-foreground">By account</p>
          {amounts.map(({ account, total, amount, share, blank }) => {
            const plan = plans.get(account.id)
            return (
              <div
                key={account.id}
                className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-2.5 gap-y-0.5 py-2 text-ui"
              >
                <span className="inline-flex min-w-0 items-center gap-2 wrap-anywhere">
                  <Dot account={account} />
                  {account.name}
                  {account.machine && (
                    <span className="text-muted-foreground">
                      {account.machine}
                    </span>
                  )}
                  {account.harness && account.harness !== account.name && (
                    <span className="text-muted-foreground/70">
                      {account.harness}
                    </span>
                  )}
                </span>
                <span className="text-right tabular-nums">{amount}</span>
                <span className="text-meta wrap-anywhere text-muted-foreground">
                  {[
                    plan,
                    !blank &&
                      `${total.prompts.toLocaleString("en")} ${unit(total.prompts, "prompt")}`,
                    cost && total.unpriced > 0 && `${total.unpriced} unpriced`,
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
                {shares && (
                  <>
                    <span className="text-right text-meta text-muted-foreground tabular-nums">
                      {Math.round(share * 100)}%
                    </span>
                    <div className="relative col-span-2 mt-1.5 h-0.5 rounded-full bg-muted">
                      <div
                        className="absolute inset-y-0 left-0 rounded-full"
                        style={{
                          width: `${share * 100}%`,
                          background: account.colour,
                        }}
                      />
                    </div>
                  </>
                )}
              </div>
            )
          })}
        </div>
        <div>
          <p className="mb-2.5 text-meta text-muted-foreground">By model</p>
          {models.map((m) => (
            <div
              key={m.model}
              className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-2.5 gap-y-0.5 py-2 text-ui"
            >
              <span className="font-mono text-code wrap-anywhere">
                {m.model}
              </span>
              <span className="text-right tabular-nums">{m.amount}</span>
              <span className="text-meta wrap-anywhere text-muted-foreground">
                {m.accounts.map(nameOf).join(", ")}
              </span>
              <span className="text-right text-meta text-muted-foreground tabular-nums">
                {m.requests.toLocaleString("en")} req
                {cost &&
                  m.unpriced > 0 &&
                  !unpriced(m) &&
                  ` · ${m.unpriced} unpriced`}
              </span>
            </div>
          ))}
        </div>
      </div>
      <footer className="mt-5 border-t border-border pt-3 text-meta text-muted-foreground">
        <p>
          {usage.missing
            ? "Journals include sessions outside Banda. Each request counts toward one selected source."
            : "Local journals include sessions outside Banda. Shared folders count once."}
        </p>
        {cost && usage.mixedPrices && (
          <p>Machines use different price tables.</p>
        )}
        {cost && !usage.mixedPrices && usage.price_revision && (
          <p title={usage.price_revision}>
            Recorded costs or standard API rates · Price table{" "}
            {usage.price_revision.slice(0, 7)}
          </p>
        )}
      </footer>
    </div>
  )
}

/** Input, cache read, cache write and output, in shades of the text. */
function Split({ tokens }: { tokens: Counted["total"]["tokens"] }) {
  const all = tokensOf(tokens)
  const parts = [
    ["Input", tokens.input, "bg-foreground/28"],
    ["Cache read", tokens.cache_read, "bg-foreground/50"],
    ["Cache write", tokens.cache_write, "bg-foreground/70"],
    ["Output", tokens.output, "bg-foreground/92"],
  ] as const
  const hit = hitRate(tokens)
  return (
    <div>
      <div className="mt-4 mb-2.5 flex h-1.5 gap-0.5 overflow-hidden rounded-full">
        {all > 0 &&
          parts.map(([name, value, shade]) => (
            <span
              key={name}
              className={shade}
              style={{ flex: value / all }}
              title={`${name}: ${count(value)}`}
            />
          ))}
      </div>
      <div className="flex flex-wrap gap-x-5 gap-y-1 text-meta text-muted-foreground">
        {parts.map(([name, value]) => (
          <span key={name}>
            {name}
            <b className="ml-1.5 font-medium text-foreground tabular-nums">
              {count(value)}
            </b>
          </span>
        ))}
        {hit !== undefined && (
          <span className="text-muted-foreground/70">
            cache hit {Math.round(hit * 100)}%
          </span>
        )}
      </div>
    </div>
  )
}

/** The 24 hours' sums are by day too, so no chart over time: the accounts'
 * shares in one stacked bar. */
function Shares({
  shares,
  write,
}: {
  shares: readonly ByAccount[]
  write: (value: number) => string
}) {
  return (
    <div className="mt-3 flex h-2.5 gap-0.5 overflow-hidden rounded-full">
      {shares
        .filter((s) => s.value > 0)
        .map(({ account, value, share }) => (
          <span
            key={account.id}
            style={{ flex: share, background: account.colour }}
            title={`${nameOf(account)}: ${write(value)}, ${Math.round(share * 100)}%`}
          />
        ))}
    </div>
  )
}

function DaysChart({
  days,
  partial,
  accounts,
  form,
  write,
  wide,
}: {
  days: Day[]
  partial: boolean
  accounts: readonly Account[]
  form: Form
  write: (value: number) => string
  wide: boolean
}) {
  const config: ChartConfig = Object.fromEntries(
    accounts.map((a) => [
      a.key,
      {
        label: nameOf(a),
        color: a.colour,
      },
    ])
  )
  const place = new Map(accounts.map((a, i) => [a.key, i]))
  const axes = (
    <>
      <CartesianGrid vertical={false} />
      <XAxis
        dataKey="day"
        tick={{ fill: "var(--muted-foreground)" }}
        tickLine={false}
        axisLine={false}
        tickMargin={10}
        minTickGap={40}
        tickFormatter={dayWords}
      />
      <YAxis
        tick={{ fill: "var(--muted-foreground)" }}
        tickLine={false}
        axisLine={false}
        width="auto"
        tickMargin={6}
        tickCount={4}
        tickFormatter={write}
      />
      <ChartTooltip
        // The top of the stack first, as the chart draws it.
        itemSorter={(item) => -(place.get(String(item.dataKey)) ?? 0)}
        content={
          <ChartTooltipContent
            indicator="line"
            className="min-w-44"
            labelFormatter={(_, payload) =>
              dayWords(Number(payload[0]?.payload?.day))
            }
            value={write}
            total={partial ? "Subtotal" : "Total"}
          />
        }
      />
    </>
  )
  const margin = { top: 6, right: 6, left: 0, bottom: 0 }
  return (
    <ChartContainer
      config={config}
      className="mt-1.5 aspect-auto h-56 w-full @md/usage:h-64"
    >
      {form === "area" ? (
        <AreaChart data={days} margin={margin}>
          <defs>
            {accounts.map((a) => (
              <linearGradient
                key={a.key}
                id={`usage-${a.key}`}
                x1="0"
                y1="0"
                x2="0"
                y2="1"
              >
                <stop offset="5%" stopColor={a.colour} stopOpacity={0.32} />
                <stop offset="95%" stopColor={a.colour} stopOpacity={0.02} />
              </linearGradient>
            ))}
          </defs>
          {axes}
          {accounts.map((a) => (
            <Area
              key={a.key}
              dataKey={a.key}
              type="monotone"
              stackId="1"
              stroke={a.colour}
              strokeWidth={1.5}
              fill={`url(#usage-${a.key})`}
              dot={false}
              activeDot={{ r: 3, strokeWidth: 0 }}
              isAnimationActive={false}
            />
          ))}
        </AreaChart>
      ) : (
        <BarChart data={days} margin={margin} barCategoryGap={wide ? 1 : 3}>
          {axes}
          {accounts.map((a, i) => (
            <Bar
              key={a.key}
              dataKey={a.key}
              stackId="1"
              fill={a.colour}
              stroke="var(--background)"
              strokeWidth={1}
              radius={i === accounts.length - 1 ? [3, 3, 0, 0] : 0}
              isAnimationActive={false}
            />
          ))}
        </BarChart>
      )}
    </ChartContainer>
  )
}
