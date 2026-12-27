/** The small parts the Usage page and the bar's popover share. */
import type { LimitWindow } from "@banda/contract/harnesses"
import { usedOf } from "@banda/ui/hooks/use-starts-on"
import { cn } from "@banda/ui/lib/utils"
import { awaiting, elapsedOf, percent, warns } from "./limits"

/** The same track and number in Usage and the bar's popover; the tick of
 * even pace goes where it is `brief`. The parent supplies the widths. */
export function LimitMeter({
  window,
  now,
  warn,
  brief = false,
}: {
  window: LimitWindow
  now: number
  warn: number | undefined
  brief?: boolean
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
  const elapsed = brief ? undefined : elapsedOf(window, now)
  const loud = warns(window, now, warn)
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
            loud ? "text-warning" : "opacity-80"
          )}
          style={{ width: `${used}%` }}
        />
        {elapsed !== undefined && (
          <span
            className="absolute top-1/2 h-2.5 w-px -translate-y-1/2 bg-muted-foreground"
            style={{ left: `${elapsed}%` }}
            title={`Even pace: ${Math.round(elapsed)}% used by now`}
          />
        )}
      </span>
      <span
        className={cn(
          "min-w-10 text-right font-medium tabular-nums",
          loud && "text-warning"
        )}
      >
        {percent(used)}
      </span>
    </>
  )
}

/** A Harness's dot, in its colour of the chart. */
export function Dot({ colour }: { colour: string }) {
  return (
    <i
      aria-hidden
      className="inline-block size-2 shrink-0 rounded-full"
      style={{ background: colour }}
    />
  )
}

/** A quiet line in place of what is not there yet, or at all. */
export function Quiet({ children }: { children: React.ReactNode }) {
  return <p className="text-ui text-muted-foreground">{children}</p>
}
