/**
 * The Usage Pane `harnesses.usage` (ADR 0043, decision 6; ADR 0055,
 * decisions 4 and 5): each account's limits, and the cost and tokens in
 * the Harnesses' own journals on its machine, by day, account and model.
 * It is the machine's, as the module is: every Project shows the same,
 * and the window's switch says which machine's (ADR 0120, decision 5).
 */
import { PaneHeader } from "@banda/ui/components/pane-header"
import { Segment, Segments } from "@banda/ui/components/segments"
import {
  Tabs,
  TabsList,
  TabsTrigger,
  TabsContent,
} from "@banda/ui/components/tabs"
import {
  READ_AGAIN,
  useMachineLive,
  type Source,
} from "@banda/ui/hooks/use-live"
import { useAccounts } from "@banda/ui/hooks/use-harnesses"
import { useLimitsLive } from "@banda/ui/hooks/use-starts-on"
import { useNow } from "@banda/ui/hooks/use-now"
import { cn } from "@banda/ui/lib/utils"
import { MINUTE } from "@banda/ui/lib/words"
import { definePane, type PaneProps } from "@banda/ui/pane"
import { GaugeIcon } from "lucide-react"
import { lazy, Suspense, useEffect, useMemo, useState } from "react"
import { LimitsTab } from "./LimitsTab"
import { Dot, Quiet } from "./parts"
import type { Form } from "./Spend"
import {
  type Account,
  type Counted,
  type Period,
  PERIODS,
  accountsOf,
  counterFor,
  selected,
} from "./usage"

export type UsageArgs = {
  tab: "limits" | "cost" | "tokens"
  period: Period
  /** Each tab's chart: Cost an area, Tokens bars, by default. */
  cost: Form
  tokens: Form
  /** The machine it counts, by its Host scope's ID, as the window's
   * switch "Usage for" picked it; none for the one the Person is on (ADR
   * 0120, decision 5). The Pane's `engine` is that machine's. */
  machine?: string
}

const START: UsageArgs = {
  tab: "limits",
  period: "7d",
  cost: "area",
  tokens: "bars",
}

export const usagePane = definePane<UsageArgs>({
  kind: "harnesses.usage",
  name: "Usage",
  title: () => "Usage",
  icon: GaugeIcon,
  sheet: true,
  // It reaches its machine through the API alone: another machine's
  // Usage is that machine's own journals, counted there.
  elsewhere: true,
  start: START,
  header: false,
  // One Usage per Project: another tab or period is the same Pane.
  identity: () => "usage",
  Pane: UsagePane,
})

/** The charts load with the Pane's first Cost or Tokens, not with the
 * window: Recharts is the heaviest part of the module. */
const Spend = lazy(() =>
  import("./Spend").then(({ Spend }) => ({ default: Spend }))
)

const TABS = [
  ["limits", "Limits"],
  ["tokens", "Tokens"],
  ["cost", "Cost"],
] as const

function UsagePane({ engine, args, update, close }: PaneProps<UsageArgs>) {
  const { tab, period } = { ...START, ...args }
  const now = useNow(MINUTE)
  const list = useAccounts(engine)
  const limits = useLimitsLive(engine, now)
  useEffect(() => {
    // The engine publishes its answer on the same log the widget follows.
    void engine.call("harnesses.limits", { read: true }).catch(() => undefined)
  }, [engine])

  // Only Cost and Tokens ask for the journals. Keep the first scan and
  // the selection across changes of chart, period and tab.
  const count = useMemo(
    () => counterFor((span) => engine.call("harnesses.usage", span)),
    [engine]
  )
  const source = useMemo<Source<Counted>>(
    () => ({
      read: () => count(period),
      filter: {
        module: "harnesses",
        kinds: ["account_changed", "list_changed", "usage_changed"],
      },
      apply: () => READ_AGAIN,
    }),
    [count, period]
  )
  const usage = useMachineLive(engine, tab === "limits" ? null : source, now)
  // Account IDs are local to an engine. Keep the header and its machine
  // switch mounted so arrow keys stay on the newly selected machine.
  const [filter, setFilter] = useState({ engine, off: new Set<string>() })
  const accounts = accountsOf(
    list,
    usage.state === "ready" ? usage.view.reads.map((r) => r.harness) : []
  )
  const on = selected(
    accounts,
    filter.engine === engine ? filter.off : new Set()
  )
  const plans = new Map(
    limits.state === "ready"
      ? limits.view.limits.flatMap((l) =>
          [l.harness, ...(l.also ?? [])].map((id) => [id, l.plan] as const)
        )
      : []
  )
  return (
    <Tabs
      value={tab}
      onValueChange={(value) => {
        if (value === "tokens" || value === "limits" || value === "cost")
          update({ ...START, ...args, tab: value })
      }}
      className="@container/usage h-full min-h-0 gap-0"
    >
      <PaneHeader title="Usage" icon={usagePane.icon} onClose={close}>
        <span className="shrink-0 font-medium">Usage</span>
        <TabsList
          aria-label="Usage"
          activateOnFocus
          className="ml-1 gap-3 self-stretch @md/usage:ml-3 @md/usage:gap-4"
        >
          {TABS.map(([id, words]) => (
            <TabsTrigger
              key={id}
              value={id}
              className="h-full rounded-none border-b-2 border-transparent px-0 text-muted-foreground focus-visible:ring-inset aria-selected:border-foreground aria-selected:bg-transparent"
            >
              {words}
            </TabsTrigger>
          ))}
        </TabsList>
      </PaneHeader>
      <TabsContent
        value={tab}
        className="block min-h-0 flex-1 overflow-y-auto p-4 @md/usage:p-5"
      >
        {tab === "limits" ? (
          <LimitsTab live={limits} list={list} now={now} />
        ) : (
          <>
            <div className="mb-5 flex flex-wrap items-start justify-between gap-3">
              {accounts.length > 1 && (
                <div
                  role="group"
                  aria-label="Accounts"
                  className="-ml-2 flex min-w-0 flex-wrap gap-1"
                >
                  {accounts.map((account) => (
                    <Toggle
                      key={account.id}
                      account={account}
                      on={on.has(account.id)}
                      sameName={accounts.some(
                        (a) => a !== account && a.name === account.name
                      )}
                      onClick={() => {
                        if (on.has(account.id) && on.size === 1) return
                        const next = new Set(
                          accounts.filter((a) => !on.has(a.id)).map((a) => a.id)
                        )
                        if (on.has(account.id)) next.add(account.id)
                        else next.delete(account.id)
                        setFilter({ engine, off: next })
                      }}
                    />
                  ))}
                </div>
              )}
              <Segments className="ml-auto" aria-label="Period">
                {PERIODS.map((p) => (
                  <Segment
                    key={p}
                    checked={period === p}
                    onClick={() => update({ ...START, ...args, period: p })}
                  >
                    {p}
                  </Segment>
                ))}
              </Segments>
            </div>
            {usage.state === "loading" ? (
              <Quiet>Counting usage…</Quiet>
            ) : usage.state === "refused" ? (
              <Quiet>{usage.refusal.message}</Quiet>
            ) : !usage.view.reading ? (
              <Quiet>
                Usage reading is off in <code>harnesses.toml</code> under{" "}
                <code>[usage]</code>.
              </Quiet>
            ) : (
              <Suspense fallback={<Quiet>Loading the chart…</Quiet>}>
                <Spend
                  usage={usage.view}
                  accounts={accounts.filter((a) => on.has(a.id))}
                  plans={plans}
                  kind={tab}
                  period={period}
                  form={args[tab] ?? START[tab]}
                  onForm={(form) => update({ ...START, ...args, [tab]: form })}
                />
              </Suspense>
            )}
          </>
        )}
      </TabsContent>
    </Tabs>
  )
}

function Toggle({
  account,
  on,
  sameName,
  onClick,
}: {
  account: Account
  on: boolean
  sameName: boolean
  onClick: () => void
}) {
  return (
    <button
      type="button"
      aria-pressed={on}
      title={account.harness}
      onClick={onClick}
      className={cn(
        "inline-flex min-w-0 items-center gap-1.5 rounded-control px-2 py-1 text-meta transition-colors hover:bg-muted/60 focus-visible:ring-2 focus-visible:ring-ring/50",
        !on && "text-muted-foreground/70"
      )}
    >
      <Dot account={account} on={on} />
      <span className="wrap-anywhere">{account.name}</span>
      {sameName && <span className="text-muted-foreground">{account.id}</span>}
    </button>
  )
}
