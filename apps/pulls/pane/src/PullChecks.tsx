/**
 * A pull request's checks one by one (ADR 0154, decision 4): the failed
 * first, then the running, the passed and the skipped, as the engine
 * lists them, each with how long it took. A click on one opens its page,
 * as any link of the Pane opens.
 */
import type { Check, Ran } from "@banda/contract/pulls"
import { duration } from "@banda/ui/lib/words"
import {
  CircleCheckIcon,
  CircleSlashIcon,
  CircleXIcon,
  LoaderCircleIcon,
} from "lucide-react"

/** How each stands: its sign, its colour, and its word for a reader. */
const SIGNS: Record<Ran, [typeof CircleCheckIcon, string, string]> = {
  failed: [CircleXIcon, "text-destructive", "Failed"],
  running: [LoaderCircleIcon, "animate-spin text-muted-foreground", "Running"],
  passed: [CircleCheckIcon, "text-added", "Passed"],
  skipped: [CircleSlashIcon, "text-muted-foreground", "Skipped"],
}

/** How long it took, or for how long it runs. */
function took(check: Check, now: number): string {
  if (check.started_at === undefined) return ""
  // One that waits for someone has an end and runs still.
  if (check.ran === "running")
    return `running ${duration(now - check.started_at)}`
  return check.ended_at === undefined
    ? ""
    : duration(check.ended_at - check.started_at)
}

export function PullChecks({
  checks,
  now,
  open,
}: {
  checks: readonly Check[]
  now: number
  /** Opens a check's page. */
  open: (address: string, outside: boolean) => void
}) {
  if (checks.length === 0)
    return <p className="text-muted-foreground">It has no checks.</p>
  return (
    <ul className="grid text-ui">
      {checks.map((check) => {
        const [Icon, tone, said] = SIGNS[check.ran]
        const row = (
          <>
            <Icon className={`size-4 shrink-0 ${tone}`} aria-label={said} />
            <span className="min-w-0 flex-1 truncate">{check.name}</span>
            <span className="shrink-0 text-meta text-muted-foreground tabular-nums">
              {took(check, now)}
            </span>
          </>
        )
        const { url } = check
        return (
          <li key={check.name}>
            {url ? (
              <button
                type="button"
                className="flex h-8 w-full items-center gap-2 rounded-control px-1.5 text-left hover:bg-accent"
                onClick={(event) => open(url, event.ctrlKey || event.metaKey)}
              >
                {row}
              </button>
            ) : (
              <div className="flex h-8 items-center gap-2 px-1.5">{row}</div>
            )}
          </li>
        )
      })}
    </ul>
  )
}
