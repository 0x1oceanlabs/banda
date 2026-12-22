/** All enabled accounts in view. A shared login has one row.
 * Keep names in one column when the window is common to the group. */
import type {
  AccountList,
  Limits,
  LimitsNow,
  LimitWindow,
} from "@banda/contract/harnesses"
import { Emblem, emblemOf } from "@banda/ui/components/emblem"
import type { Live } from "@banda/ui/hooks/use-live"
import { fullDate, hourOf, monthDay } from "@banda/ui/lib/words"
import { ChevronRightIcon } from "lucide-react"
import {
  awaiting,
  elapsedOf,
  limitGroups,
  paceOf,
  paceWords,
  readAge,
  readAtOf,
  remaining,
  resetWords,
} from "./limits"
import { LimitMeter, Quiet } from "./parts"

export function LimitsTab({
  live,
  list,
  now,
  origins,
  warnings,
  missing,
}: {
  origins?: ReadonlyMap<string, string[]>
  warnings?: ReadonlyMap<string, number>
  missing?: string[]
  live: Live<LimitsNow>
  list: AccountList | undefined
  now: number
}) {
  if (live.state === "loading")
    return missing?.length ? null : <Quiet>Reading the limits…</Quiet>
  if (live.state === "refused") return <Quiet>{live.refusal.message}</Quiet>
  const { limits, warn } = live.view
  const groups = limitGroups(list, limits, now)
  if (groups.length === 0)
    return (
      <Quiet>
        No limits available. Check which accounts are on in Settings → Agents.
      </Quiet>
    )
  const read = readAtOf(limits)
  const meters = limits.some((l) => l.windows.length > 0)
  return (
    <div className="mx-auto max-w-2xl text-ui">
      {groups.map((group) => {
        const { id, title, accounts, plan, out } = group
        const first = accounts[0]!
        const single = accounts.length === 1
        const summary = [group.window, out > 0 && `${out} at limit`]
          .filter(Boolean)
          .join(" · ")
        return (
          <section
            key={id}
            aria-label={title}
            className="border-border py-3.5 not-first:border-t first:pt-0"
          >
            <h2 className="mb-1.5 flex flex-wrap items-center gap-x-2 gap-y-1">
              <span className="inline-flex min-w-0 items-center gap-2 font-medium">
                <span aria-hidden>
                  <Emblem
                    of={emblemOf(
                      single ? (list?.accounts ?? []) : [],
                      single ? first.id : id,
                      title
                    )}
                    className="size-4"
                  />
                </span>
                <span className="wrap-anywhere">{title}</span>
              </span>
              {single && first.name !== title && (
                <span className="wrap-anywhere">{first.name}</span>
              )}
              {plan && (
                <span className="text-meta wrap-anywhere text-muted-foreground">
                  {plan}
                </span>
              )}
              {summary && (
                <span className="ml-auto text-meta wrap-anywhere text-muted-foreground">
                  {summary}
                </span>
              )}
            </h2>
            {accounts.map((entry) => (
              <AccountRows
                key={entry.id}
                entry={entry}
                group={group}
                now={now}
                warn={warnings?.get(entry.id) ?? warn}
                machines={origins?.get(entry.id)}
              />
            ))}
          </section>
        )
      })}
      {(meters || read !== undefined) && (
        <footer className="flex flex-wrap justify-between gap-2 border-t border-border py-3 text-meta text-muted-foreground">
          {meters && <span>Used · resets in</span>}
          {read !== undefined && (
            <span title={fullDate(read)}>Checked {readAge(read, now)}</span>
          )}
        </footer>
      )}
    </div>
  )
}

type Group = ReturnType<typeof limitGroups>[number]

function AccountRows({
  entry,
  group,
  now,
  warn,
  machines,
}: {
  machines?: string[]
  entry: Group["accounts"][number]
  group: Group
  now: number
  warn: number
}) {
  const { name, limits, aliases, missing } = entry
  const single = group.accounts.length === 1
  const label = single ? undefined : name
  if (!limits)
    return (
      <p className="flex items-center gap-2 py-1 text-meta text-muted-foreground">
        {label && (
          <span className="w-16 shrink-0 text-ui wrap-anywhere text-foreground @md/usage:w-21">
            {label}
          </span>
        )}
        {machines && (
          <span className="w-24 shrink-0 wrap-anywhere">
            {machines.join(", ")}
          </span>
        )}
        <span className="wrap-anywhere">{missing}</span>
      </p>
    )
  const { windows, failed, plan } = limits
  const heading = label && !group.window && windows.length > 0
  const extra = group.plan ? undefined : plan
  return (
    <>
      {heading && (
        <h3 className="mt-2 font-medium wrap-anywhere">
          {name}
          {extra && (
            <span className="ml-2 text-meta font-normal text-muted-foreground">
              {extra}
            </span>
          )}
        </h3>
      )}
      {failed && windows.length > 0 && (
        <p className="text-meta wrap-anywhere text-warning">
          Check failed · last known limits{!heading && label && ` for ${name}`}
        </p>
      )}
      {(windows.length ? windows : [undefined]).map((window) => (
        <LimitRow
          key={window?.id ?? "unread"}
          label={heading || single ? window?.label : name}
          extra={heading ? undefined : extra}
          limits={limits}
          aliases={aliases}
          machines={machines}
          window={window}
          now={now}
          warn={warn}
        />
      ))}
    </>
  )
}

/** Keep both date and local time visible on a phone. */
function when(at: number) {
  return `${monthDay(at)}, ${hourOf(at)}`
}

function LimitRow({
  label,
  extra,
  limits,
  aliases,
  machines,
  window,
  now,
  warn,
}: {
  label?: string
  extra?: string
  limits: Limits
  aliases: string[]
  machines?: string[]
  window?: LimitWindow
  now: number
  warn: number
}) {
  const { email, read_at, note, failed } = limits
  const [short, ...models] =
    window && label === window.label ? label.split(" · ") : [label]
  const at = window?.resets_at
  const elapsed = window && elapsedOf(window, now)
  const pace = window && paceOf(window, now)
  const forecast = window && paceWords(window, now)
  return (
    <details className="group/limit -mx-2 rounded-control open:bg-foreground/4">
      <summary className="cursor-pointer list-none rounded-control px-2 hover:bg-foreground/5 focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none">
        <span className="flex min-h-9 items-center gap-2 py-1 @md/usage:gap-3">
          {(short || machines) && (
            <span
              className={
                machines
                  ? "w-24 shrink-0 wrap-anywhere"
                  : "w-16 shrink-0 wrap-anywhere @md/usage:w-21"
              }
            >
              {short}
              {machines && (
                <span
                  className="block truncate text-meta text-muted-foreground"
                  title={machines.join(", ")}
                >
                  {machines.length > 1
                    ? `${machines.length} machines`
                    : machines[0]}
                </span>
              )}
              {extra && (
                <span className="block text-meta text-muted-foreground">
                  {extra}
                </span>
              )}
            </span>
          )}
          {window ? (
            <>
              <span className="grid min-w-0 flex-1 grid-cols-[1fr_auto] items-center gap-2 @md/usage:gap-4">
                <LimitMeter window={window} now={now} warn={warn} />
              </span>
              <span
                className="w-14 shrink-0 text-right text-meta text-muted-foreground tabular-nums @md/usage:w-21"
                title={at === undefined ? undefined : fullDate(at)}
              >
                {at === undefined || awaiting(window, now) ? (
                  <span aria-hidden>—</span>
                ) : (
                  <>
                    <span className="sr-only">Resets in </span>
                    {remaining(at, now)}
                  </>
                )}
              </span>
            </>
          ) : (
            <>
              <span className="min-w-0 flex-1 text-meta wrap-anywhere text-muted-foreground">
                {failed
                  ? "Check failed"
                  : (note ??
                    (read_at === undefined
                      ? "Awaiting read"
                      : "No limits reported"))}
              </span>
              <span className="text-muted-foreground">—</span>
              <span className="w-14 shrink-0 text-right text-meta text-muted-foreground @md/usage:w-21">
                —
              </span>
            </>
          )}
          <ChevronRightIcon
            aria-hidden
            className="size-3.5 shrink-0 text-muted-foreground group-open/limit:rotate-90"
          />
        </span>
        {models.length > 0 && (
          <span className="block pb-1 text-meta wrap-anywhere text-muted-foreground">
            {models.join(" · ")}
          </span>
        )}
      </summary>
      <div className="flex flex-col gap-1 px-2 pb-3 text-meta wrap-anywhere text-muted-foreground">
        {window && (
          <p>
            {pace && <span className={pace.tone}>{pace.words} · </span>}
            {elapsed !== undefined && <>Even pace {Math.round(elapsed)}% · </>}
            <span className="inline-block">
              {at === undefined || awaiting(window, now)
                ? resetWords(window, now)
                : `Resets ${when(at)}`}
            </span>
          </p>
        )}
        {forecast && <p className="text-warning">{forecast}</p>}
        {machines && <p>{machines.join(", ")}</p>}
        {aliases.length > 0 && <p>Shared with {aliases.join(", ")}</p>}
        {(email || read_at !== undefined) && (
          <p className="flex flex-wrap justify-between gap-x-3">
            {email && <span>{email}</span>}
            {read_at !== undefined && (
              <span title={fullDate(read_at)}>
                Checked {readAge(read_at, now)} · {when(read_at)}
              </span>
            )}
          </p>
        )}
        {note && (window || failed) && <p>{note}</p>}
        {failed && (
          <p className="text-warning">
            {failed.why} · {when(failed.at)}
          </p>
        )}
      </div>
    </details>
  )
}
