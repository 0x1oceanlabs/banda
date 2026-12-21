/** The Usage Pane's small parts, which its tabs share. */
import type { LimitWindow } from "@banda/contract/harnesses"
import { usedOf } from "@banda/ui/hooks/use-starts-on"
import { cn } from "@banda/ui/lib/utils"
import { awaiting, elapsedOf, percent, toneOf } from "./limits"
import type { Account } from "./usage"

/** The same track, even-pace tick and number in Usage and the bar's
 * popover. The parent supplies the width of the track and the number. */
export function LimitMeter({
  window,
  now,
  warn,
}: {
  window: LimitWindow
  now: number
  warn: number
}) {
  const used = usedOf(window, now)
  if (awaiting(window, now))
    return (
      <>
        <span className="text-meta text-muted-foreground">Awaiting read</span>
        <span className="min-w-10 text-right text-muted-foreground tabular-nums">
          {percent(used)}
        </span>
      </>
    )
  const elapsed = elapsedOf(window, now)
  const tone = toneOf(used, warn)
  return (
    <>
      <span
        className="relative h-1 rounded-full bg-foreground/10"
        role="meter"
        aria-label={`${window.label} used`}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={used}
      >
        <span
          className={cn(
            "absolute inset-y-0 left-0 rounded-full bg-current",
            tone,
            used < warn && "opacity-80"
          )}
          style={{ width: `${used}%` }}
        />
        {elapsed !== undefined && used < 100 && (
          <span
            className="absolute top-1/2 h-2.5 w-px -translate-y-1/2 bg-muted-foreground"
            style={{ left: `${elapsed}%` }}
            title={`Even pace: ${Math.round(elapsed)}% used by now`}
          />
        )}
      </span>
      <span
        className={cn("min-w-10 text-right font-medium tabular-nums", tone)}
      >
        {percent(used)}
      </span>
    </>
  )
}

/** An account's dot, in its colour. */
export function Dot({
  account,
  on = true,
}: {
  account: Account
  on?: boolean
}) {
  return (
    <i
      aria-hidden
      className={cn(
        "inline-block size-1.5 shrink-0 rounded-full",
        !on && "ring-[1.5px] ring-muted-foreground/60 ring-inset"
      )}
      style={on ? { background: account.colour } : undefined}
    />
  )
}

/** A quiet line in place of what is not there yet, or at all. */
export function Quiet({ children }: { children: React.ReactNode }) {
  return <p className="text-ui text-muted-foreground">{children}</p>
}
