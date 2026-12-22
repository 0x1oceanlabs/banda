/** Usage opens on all machines (ADR 0212). A pick in the Sheet keeps
 * the three tabs on one machine until the Person picks another. */
import { PaneHeader } from "@banda/ui/components/pane-header"
import { Segment, Segments } from "@banda/ui/components/segments"
import {
  Tabs,
  TabsList,
  TabsTrigger,
  TabsContent,
} from "@banda/ui/components/tabs"
import { useNow } from "@banda/ui/hooks/use-now"
import { cn } from "@banda/ui/lib/utils"
import { MINUTE } from "@banda/ui/lib/words"
import { definePane, type PaneProps } from "@banda/ui/pane"
import { GaugeIcon } from "lucide-react"
import { lazy, Suspense, useState } from "react"
import { LimitsTab } from "./LimitsTab"
import { useReadings } from "./readings"
import { Dot, Quiet } from "./parts"
import type { Form } from "./Spend"
import { type Account, type Period, PERIODS, selected } from "./usage"

export type UsageArgs = {
  tab: "limits" | "cost" | "tokens"
  period: Period
  /** Each tab's chart: Cost an area, Tokens bars, by default. */
  cost: Form
  tokens: Form
  /** The selected Host scope. None for all machines (ADR 0212). */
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
  across: true,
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

function UsagePane({
  engine,
  machines,
  args,
  update,
  close,
}: PaneProps<UsageArgs>) {
  const { tab, period } = { ...START, ...args }
  const now = useNow(MINUTE)
  const { observers, limits, usage, accounts, plans, missing, offline } =
    useReadings(
      engine,
      machines,
      tab === "limits" ? undefined : period,
      now,
      args.machine
    )
  // Keep the header mounted as the machine changes. The filter belongs
  // to a single scope, including the distinction between here and all.
  const across = !!machines?.length
  const [filter, setFilter] = useState({
    engine,
    across,
    off: new Set<string>(),
  })
  const on = selected(
    accounts,
    filter.engine === engine && filter.across === across
      ? filter.off
      : new Set()
  )
  const away = (
    <Quiet>No reading for this view while the machine is away.</Quiet>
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
      {observers}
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
        {missing.length > 0 && (
          <p
            role="status"
            className="mx-auto mb-3 max-w-2xl text-meta wrap-anywhere text-warning"
          >
            {across && "Partial · "}
            {missing.join(" · ")}
          </p>
        )}
        {tab === "limits" ? (
          offline ? (
            away
          ) : (
            <LimitsTab {...limits} now={now} />
          )
        ) : (
          <>
            <div className="mb-5 flex flex-wrap items-start justify-between gap-3">
              {!offline && accounts.length > 1 && (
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
                      onClick={() => {
                        if (on.has(account.id) && on.size === 1) return
                        const next = new Set(
                          accounts.filter((a) => !on.has(a.id)).map((a) => a.id)
                        )
                        if (on.has(account.id)) next.add(account.id)
                        else next.delete(account.id)
                        setFilter({ engine, across, off: next })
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
            {offline ? (
              away
            ) : usage.state === "loading" ? (
              !missing.length && <Quiet>Counting usage…</Quiet>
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
  onClick,
}: {
  account: Account
  on: boolean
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
      {account.machine && (
        <span className="wrap-anywhere text-muted-foreground">
          {account.machine}
        </span>
      )}
    </button>
  )
}
