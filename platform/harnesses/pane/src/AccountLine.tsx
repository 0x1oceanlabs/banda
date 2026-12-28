/**
 * An account on the Usage page (ADR 0216, decision 4): one line, with its
 * fullest limit and when that has room again. One that is out says only
 * when it is back, and one that runs out before its reset says so under it
 * (ADR 0223). A press opens the rest, as in the bar's popover
 * (`AccountFacts`): its other limits, its pace, the machines it is used on
 * and when it was read.
 */
import type { LimitWindow } from "@banda/contract/harnesses"
import { outOf, usedOf } from "@banda/ui/hooks/use-starts-on"
import { cn } from "@banda/ui/lib/utils"
import { fullDate, hourOf, monthDay } from "@banda/ui/lib/words"
import type { ReactNode } from "react"
import {
  type Entry,
  awaiting,
  backWords,
  elapsedOf,
  fullestWindow,
  paceOf,
  paceWords,
  percent,
  readAge,
  remaining,
  resetWords,
  saysOf,
  warns,
} from "./limits"
import { LimitMeter } from "./parts"

/** Keep both date and local time visible on a phone. */
const when = (at: number) => `${monthDay(at)}, ${hourOf(at)}`

export function AccountLine({
  entry,
  /** Its Harness's lines have these above them, where they are the same. */
  group,
  machines = [],
  /** Another account beside it has its name: its machine tells them apart. */
  twice = false,
  now,
  spent,
  more,
}: {
  entry: Entry
  group: { window?: string; plan?: string }
  machines?: readonly string[]
  twice?: boolean
  now: number
  /** What it spent, in a column of its own: a value, or a word in place of
   * one. */
  spent: { amount: string; valued: boolean }
  /** More of its facts, after the limits. */
  more?: ReactNode
}) {
  const { limits, name } = entry
  const window = limits && fullestWindow(limits, now)
  const out = outOf(limits, now)
  const label = window && window.label !== group.window && window.label
  const machine = twice && machines[0]
  const says = limits?.failed ? "Check failed" : saysOf(entry)
  // Said in sight only while the line warns.
  const early =
    window && warns(window, now, limits.warn)
      ? paceWords(window, now)
      : undefined
  return (
    <details className="-mx-2 rounded-control open:bg-foreground/4">
      <summary
        aria-label={name}
        className="flex min-h-8 cursor-pointer list-none flex-wrap items-center gap-x-2.5 rounded-control px-2 py-1 tabular-nums hover:bg-foreground/5 focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
      >
        <span
          className={cn(
            "w-20 shrink-0 @md/usage:w-28",
            out && "text-muted-foreground"
          )}
        >
          <span className="block truncate" title={name}>
            {name}
          </span>
          {window && limits.failed ? (
            <span
              className="block truncate text-meta text-warning"
              title={limits.failed.why}
            >
              Check failed
            </span>
          ) : (
            <span className="block truncate text-meta text-muted-foreground">
              {[label, machine].filter(Boolean).join(" · ")}
            </span>
          )}
        </span>
        {out ? (
          <span
            className="min-w-0 flex-1 text-right text-meta text-muted-foreground"
            title={out.until === undefined ? undefined : fullDate(out.until)}
          >
            {backWords(out.until, now)}
          </span>
        ) : window ? (
          <>
            <span className="grid min-w-0 flex-1 grid-cols-[1fr_auto] items-center gap-2">
              <LimitMeter window={window} now={now} warn={limits.warn} />
            </span>
            <Reset at={window.resets_at} now={now} />
          </>
        ) : (
          <span className="min-w-0 flex-1 truncate text-meta text-muted-foreground">
            {says}
          </span>
        )}
        <span
          className={cn(
            "w-16 shrink-0 text-right @md/usage:w-20",
            !spent.valued && "text-meta text-muted-foreground"
          )}
        >
          {spent.amount}
        </span>
        {early && (
          <span className="basis-full pb-0.5 text-meta text-muted-foreground">
            {early}
          </span>
        )}
      </summary>
      <AccountFacts
        entry={entry}
        name={name}
        plan={group.plan}
        machines={machines}
        said={early}
        now={now}
        more={more}
      />
    </details>
  )
}

/** What a press on an account's line opens, on the page and in the bar's
 * popover. */
export function AccountFacts({
  entry: { name, limits, aliases, missing },
  name: called,
  plan,
  machines,
  said,
  now,
  more,
}: {
  entry: Entry
  /** What its line calls it, and the plan and the pace said there. */
  name: string
  plan?: string
  said?: string
  machines: readonly string[]
  now: number
  more?: ReactNode
}) {
  return (
    <div className="flex flex-col gap-1 px-2 pt-0.5 pb-2.5 text-meta wrap-anywhere text-muted-foreground">
      {limits?.windows.map((w) => (
        <Fact key={w.id} name={w.label} title={resetWords(w, now)}>
          <Window window={w} now={now} warn={limits.warn} />
        </Fact>
      ))}
      {limits?.windows.map((w) => {
        const words = paceWords(w, now)
        return (
          words &&
          words !== said && (
            <p
              key={w.id}
              className={cn(warns(w, now, limits.warn) && "text-warning")}
            >
              {words}
            </p>
          )
        )
      })}
      {more}
      {machines.length > 0 && <Fact name="Used on">{machines.join(", ")}</Fact>}
      {aliases.length > 0 && (
        <Fact name="Shared with">{aliases.join(", ")}</Fact>
      )}
      {called !== name && <Fact name="Account">{name}</Fact>}
      {limits?.plan && !plan && <Fact name="Plan">{limits.plan}</Fact>}
      {limits?.email && <Fact name="Signed in as">{limits.email}</Fact>}
      {limits?.read_at !== undefined && (
        <Fact name="Checked" title={fullDate(limits.read_at)}>
          {readAge(limits.read_at, now)}
        </Fact>
      )}
      {limits?.note && limits.windows.length > 0 && <p>{limits.note}</p>}
      {limits?.failed && (
        <p className="text-warning">
          {limits.failed.why} · {when(limits.failed.at)}
        </p>
      )}
      {/* Whole, where the line above cuts it. */}
      {!limits && missing && <p>{missing}</p>}
    </div>
  )
}

/** One line of what an account's line opens: a word, and what it is. */
export function Fact({
  name,
  title,
  children,
}: {
  name: string
  title?: string
  children: ReactNode
}) {
  return (
    <p className="flex justify-between gap-4" title={title}>
      <span className="shrink-0">{name}</span>
      <span className="min-w-0 text-right text-foreground/85 tabular-nums">
        {children}
      </span>
    </p>
  )
}

/** When a limit has room again, short. */
function Reset({ at, now }: { at: number | undefined; now: number }) {
  return (
    <span
      className="w-14 shrink-0 text-right text-meta text-muted-foreground @md/usage:w-28"
      title={at === undefined ? undefined : fullDate(at)}
    >
      {at === undefined || at <= now ? (
        <span aria-hidden>—</span>
      ) : (
        <>
          <span className="sr-only @md/usage:not-sr-only">{"resets in "}</span>
          {remaining(at, now)}
        </>
      )}
    </span>
  )
}

function Window({
  window,
  now,
  warn,
}: {
  window: LimitWindow
  now: number
  warn: number | undefined
}) {
  const pace = paceOf(window, now)
  const elapsed = elapsedOf(window, now)
  const at = window.resets_at
  return (
    <>
      {percent(usedOf(window, now))}
      {pace && (
        <span
          className={
            warns(window, now, warn) ? "text-warning" : "text-muted-foreground"
          }
          title={
            elapsed === undefined
              ? undefined
              : `Even pace ${Math.round(elapsed)}%`
          }
        >
          {" "}
          · {pace}
        </span>
      )}
      {at !== undefined && !awaiting(window, now) && ` · ${when(at)}`}
    </>
  )
}
