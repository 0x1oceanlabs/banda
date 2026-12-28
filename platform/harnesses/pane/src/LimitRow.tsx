/**
 * An account in the bar's popover (ADR 0223, decision 4): one line, never
 * two, with its name, its fullest limit, and the day that has room again,
 * or the day it runs out where that comes first. A press opens the rest
 * (`AccountFacts`).
 */
import { cn } from "@banda/ui/lib/utils"
import { fullDate } from "@banda/ui/lib/words"
import type { ReactNode } from "react"
import { AccountFacts } from "./AccountLine"
import { type Row, staleOf } from "./limits"
import { LimitMeter } from "./parts"

export function LimitRow({
  row: { name, machine, entries, window, call, when, at },
  emblem,
  machines,
  away,
  now,
  more,
}: {
  row: Row
  /** Its Harness's, where it stands for the whole of it. */
  emblem: ReactNode
  machines: readonly string[]
  away: boolean
  now: number
  more: ReactNode
}) {
  const [entry] = entries
  const limits = entry.limits!
  return (
    <details
      className={cn(
        "-mx-2 rounded-control open:bg-foreground/4",
        (away || staleOf(limits, now)) && "opacity-60"
      )}
    >
      <summary
        aria-label={machine ? `${name}, ${machine}` : name}
        className="flex h-6.5 cursor-pointer list-none items-center gap-2 rounded-control px-2 tabular-nums hover:bg-foreground/5 focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
      >
        <span aria-hidden className="flex size-4 shrink-0">
          {emblem}
        </span>
        <span
          className={cn(
            "flex w-26 shrink-0 items-baseline gap-1",
            emblem && "font-medium",
            call === 2 && "text-muted-foreground"
          )}
          title={machine ? `${name}, ${machine}` : name}
        >
          <span className="min-w-0 truncate">{name}</span>
          {machine && (
            <span className="max-w-14 shrink-0 truncate text-meta text-muted-foreground">
              {machine}
            </span>
          )}
        </span>
        <span className="grid min-w-0 flex-1 grid-cols-[1fr_auto] items-center gap-2">
          <LimitMeter window={window} now={now} warn={limits.warn} brief />
        </span>
        <span
          className={cn(
            "min-w-17 shrink-0 text-right text-meta whitespace-nowrap",
            call === 1 ? "text-warning" : "text-muted-foreground"
          )}
          title={at === undefined ? undefined : fullDate(at)}
        >
          {when}
        </span>
      </summary>
      <AccountFacts
        entry={entry}
        name={name}
        machines={machines}
        now={now}
        more={more}
      />
    </details>
  )
}
