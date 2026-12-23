/**
 * An account on the Usage page and in the bar's popover (ADR 0216,
 * decisions 4 and 5): one line, with its fullest limit and when that has
 * room again. A press opens the rest: its other limits, its pace, the
 * machines it is used on and when it was read.
 */
import type { LimitWindow } from "@banda/contract/harnesses"
import { outOf, usedOf } from "@banda/ui/hooks/use-starts-on"
import { cn } from "@banda/ui/lib/utils"
import { fullDate, hourOf, monthDay } from "@banda/ui/lib/words"
import type { ReactNode } from "react"
import {
  type Entry,
  awaiting,
  elapsedOf,
  fullestWindow,
  paceOf,
  paceWords,
  percent,
  readAge,
  remaining,
  resetWords,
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
  away = false,
  now,
  warn,
  spent,
  more,
}: {
  entry: Entry
  group: { window?: string; plan?: string }
  machines?: readonly string[]
  twice?: boolean
  away?: boolean
  now: number
  warn: number
  /** What it spent, in a column of its own on the page: a value, or a
   * word in place of one. */
  spent?: { amount: string; valued: boolean }
  /** More of its lines, after the limits. */
  more?: ReactNode
}) {
  const { name, limits, aliases, missing } = entry
  const window = limits && fullestWindow(limits, now)
  const out = outOf(limits, now)
  const under = [
    window && window.label !== group.window && window.label,
    twice && machines[0],
  ].filter(Boolean)
  const says = limits
    ? limits.failed
      ? "Check failed"
      : (limits.note ??
        (limits.read_at === undefined ? "Awaiting read" : "No limits reported"))
    : missing
  return (
    <details
      className={cn(
        "group/account -mx-2 rounded-control open:bg-foreground/4",
        away && "opacity-60"
      )}
    >
      <summary
        aria-label={name}
        className="flex min-h-8 cursor-pointer list-none items-center gap-2.5 rounded-control px-2 py-1 tabular-nums hover:bg-foreground/5 focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
      >
        <span className="w-20 shrink-0 @md/usage:w-28">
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
            under.length > 0 && (
              <span
                className="block truncate text-meta text-muted-foreground"
                title={under.join(" · ")}
              >
                {under.join(" · ")}
              </span>
            )
          )}
        </span>
        {window ? (
          <>
            <span className="grid min-w-0 flex-1 grid-cols-[1fr_auto] items-center gap-2">
              <LimitMeter window={window} now={now} warn={warn} />
            </span>
            <Reset
              at={out ? out.until : window.resets_at}
              now={now}
              out={!!out}
            />
          </>
        ) : (
          <span className="min-w-0 flex-1 truncate text-meta text-muted-foreground">
            {says}
          </span>
        )}
        {spent !== undefined && (
          <span
            className={cn(
              "w-16 shrink-0 text-right @md/usage:w-20",
              !spent.valued && "text-meta text-muted-foreground"
            )}
          >
            {spent.amount}
          </span>
        )}
      </summary>
      <div className="flex flex-col gap-1 px-2 pt-0.5 pb-2.5 text-meta wrap-anywhere text-muted-foreground">
        {limits?.windows.map((w) => (
          <Fact key={w.id} name={w.label} title={resetWords(w, now)}>
            <Window window={w} now={now} />
          </Fact>
        ))}
        {limits?.windows.map((w) => {
          const words = paceWords(w, now)
          return (
            words && (
              <p key={w.id} className="text-warning">
                {words}
              </p>
            )
          )
        })}
        {more}
        {machines.length > 0 && (
          <Fact name="Used on">{machines.join(", ")}</Fact>
        )}
        {aliases.length > 0 && (
          <Fact name="Shared with">{aliases.join(", ")}</Fact>
        )}
        {limits?.plan && !group.plan && <Fact name="Plan">{limits.plan}</Fact>}
        {limits?.email && <Fact name="Signed in as">{limits.email}</Fact>}
        {limits?.read_at !== undefined && (
          <Fact name="Checked" title={fullDate(limits.read_at)}>
            {readAge(limits.read_at, now)}
          </Fact>
        )}
        {limits?.note && window && <p>{limits.note}</p>}
        {limits?.failed && (
          <p className="text-warning">
            {limits.failed.why} · {when(limits.failed.at)}
          </p>
        )}
        {/* Whole, where the line above cuts it. */}
        {!limits && missing && <p>{missing}</p>}
      </div>
    </details>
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
function Reset({
  at,
  now,
  out,
}: {
  at: number | undefined
  now: number
  out: boolean
}) {
  return (
    <span
      className={cn(
        "w-14 shrink-0 text-right text-meta text-muted-foreground @md/usage:w-28",
        out && "text-destructive"
      )}
      title={at === undefined ? undefined : fullDate(at)}
    >
      {at === undefined || at <= now ? (
        <span aria-hidden>—</span>
      ) : (
        <>
          <span className="sr-only @md/usage:not-sr-only">
            {out ? "back in " : "resets in "}
          </span>
          {remaining(at, now)}
        </>
      )}
    </span>
  )
}

function Window({ window, now }: { window: LimitWindow; now: number }) {
  const pace = paceOf(window, now)
  const elapsed = elapsedOf(window, now)
  const at = window.resets_at
  return (
    <>
      {percent(usedOf(window, now))}
      {pace && (
        <span
          className={pace.tone}
          title={
            elapsed === undefined
              ? undefined
              : `Even pace ${Math.round(elapsed)}%`
          }
        >
          {" "}
          · {pace.words}
        </span>
      )}
      {at !== undefined && !awaiting(window, now) && ` · ${when(at)}`}
    </>
  )
}
