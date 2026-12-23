/**
 * The usage limits on the bar, the widget `harnesses.limits` (ADR 0043;
 * ADR 0055): the room left of the best account of each Harness, in the
 * look the Person picked. A click shows each account's limits.
 *
 *   in    machines   the other machines the Window shows, each with its
 *                    session: `harnesses.limits` of each, kept as this
 *                    machine's is. An account on two machines, the same
 *                    Harness and address, counts once (`onceOf`; ADR
 *                    0120, decision 5)
 *         engine     this machine's engine: `harnesses.limits`, the
 *                    limits as last read with harnesses.toml's
 *                    `[limits] warn` and `look`, read again on each
 *                    `limits_changed` and each minute; as the popover
 *                    opens, the same with `read`, which reads them anew,
 *                    and `harnesses.usage` for the last 24 hours and the
 *                    last 7 days
 *         writtenIn  the look as the file says it (`look.ts`): on a new
 *                    one, read again
 *         picked     why the file refused a look picked in Edit bar
 *         Slot       `limits.account`: what the modules put beside a
 *                    spent account, as Threads' "Move all"
 *   draws nothing until a Harness has a window; else the share spent of
 *         the fullest best account, as an icon, a meter and share, a
 *         share, or each Harness's share, in `--warning` from `warn`
 *         and `--destructive` when spent; a dot while an account is out
 *         and another of its Harness has room; faint while the last read
 *         failed and the last good one is over half an hour old. The
 *         popover: each Harness once, with a line for each account of
 *         any machine (`AccountLine`; ADR 0216, decision 5), dim while
 *         its machine is away, and the Slot's fill under a spent one of
 *         this machine; usage over the last 24 hours on all machines, a
 *         bar for each of 7 days, when the limits were read, and Usage →
 *   runs  `harnesses.usage` from Usage →, which opens the Usage Pane
 */
import type { LimitsLook, LimitsNow } from "@banda/contract/harnesses"
import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { outOf, useLimitsLive } from "@banda/ui/hooks/use-starts-on"
import { AccountLine, Fact } from "./AccountLine"
import { lastOf, localOf, machinesOf, ofId } from "./across"
import { Dot } from "./parts"
import { limitsAcross, type LimitsReading, type Seen } from "./readings"
import {
  type Counted,
  COST,
  colourOf,
  daysOf,
  costWords,
  distinct,
  spentBy,
  lastDayWords,
  unpriced,
} from "./usage"
import { useNow } from "@banda/ui/hooks/use-now"
import { clock, useMachines, useRun } from "@banda/core/react"
import { WidgetFoot } from "@banda/ui/components/widget-foot"
import { cn } from "@banda/ui/lib/utils"
import { useLook } from "@banda/ui/lib/look"
import { MINUTE, fullDate, problem } from "@banda/ui/lib/words"
import type { WidgetMachine, WidgetProps } from "@banda/ui/module"
import { useSlot } from "@banda/ui/slots"
import type { Engine } from "@banda/contract"
import { GaugeIcon } from "lucide-react"
import { Fragment, useCallback, useEffect, useMemo, useState } from "react"
import {
  type Room,
  limitGroups,
  readAge,
  readAtOf,
  roomsOf,
  shareOf,
  shortName,
  someOut,
  staleOf,
  percent,
  toneOf,
  tooltipOf,
} from "./limits"
import { picked, writtenIn } from "./look"

/** Another machine's limits, told to the widget as they are read: it
 * draws nothing. What it told last stands while the machine is away. */
function Theirs({
  machine,
  round,
  onLimits,
}: {
  machine: WidgetMachine
  round: number
  onLimits: (name: string, limits: LimitsNow | undefined) => void
}) {
  const live = useLimitsLive(machine.engine, round)
  const limits = live.state === "ready" ? live.view : undefined
  useEffect(() => {
    if (limits) onLimits(machine.name, limits)
  }, [machine.name, limits, onLimits])
  // A machine the Window shows no more counts no more.
  useEffect(
    () => () => onLimits(machine.name, undefined),
    [machine.name, onLimits]
  )
  return null
}

/** The machine's snapshot and event log keep this current even while
 * its popover is closed. Opening requests a provider read; the engine
 * owns the one-minute bound and publishes the result on that same log.
 * So for each other machine the Window shows. */
export function LimitsWidget({ engine, machines }: WidgetProps) {
  const run = useRun()
  const hereAway =
    useMachines()?.find((m) => m.host === undefined)?.state === "away"
  const [round, setRound] = useState(0)
  const now = useNow(MINUTE)
  const live = useLimitsLive(engine, now + round)
  const [theirs, setTheirs] = useState<ReadonlyMap<string, LimitsNow>>(
    new Map()
  )
  const onLimits = useCallback(
    (name: string, limits: LimitsNow | undefined) =>
      setTheirs((was) => {
        if (was.get(name) === limits) return was
        const next = new Map(was)
        if (limits) next.set(name, limits)
        else next.delete(name)
        return next
      }),
    []
  )
  const [open, setOpen] = useState(false)
  const [error, setError] = useState<string>()
  // The look written in harnesses.toml, from wherever: the engine reads the
  // file as it answers, so read again.
  const written = useLook(writtenIn, undefined)
  const [was, setWas] = useState(written)
  if (was !== written) {
    setWas(written)
    setRound((round) => round + 1)
  }
  // One the menu picked and the file refused says why.
  useEffect(() => picked.subscribe(() => setError(picked.get()?.refused)), [])
  // Followed from one place in the tree whatever the widget draws, so
  // what a machine told stands while it draws nothing.
  const followed = (
    <>
      {machines.map((machine) => (
        <Theirs
          key={machine.name}
          machine={machine}
          round={now + round}
          onLimits={onLimits}
        />
      ))}
    </>
  )
  if (live.state !== "ready") return <>{followed}</>
  const { warn, look } = live.view
  // This machine's accounts first, then each other machine's, an account
  // once: the bar counts them all (ADR 0120, decision 5).
  const ready = (view: LimitsNow): LimitsReading => ({
    list: undefined,
    limits: { state: "ready", view },
  })
  const seen = machinesOf(engine, machines, hereAway).map(
    (machine): Seen<LimitsReading> => {
      const view = machine.key ? theirs.get(machine.key) : live.view
      return { machine, reading: view && ready(view) }
    }
  )
  const all = limitsAcross(seen)
  const limits = all.live.state === "ready" ? all.live.view.limits : []
  const share = shareOf(limits, now)
  if (!share) return <>{followed}</>
  const words = tooltipOf(limits, now)
  const card = (
    <Popover
      open={open}
      onOpenChange={(opening) => {
        setOpen(opening)
        if (!opening) return
        setError(undefined)
        if (!hereAway)
          void engine
            .call("harnesses.limits", { read: true })
            .then(() => setRound((round) => round + 1))
            .catch((error) => setError(problem(error)))
        // Each machine reads its own, and says so in its own log; one
        // that is away keeps what it said.
        for (const machine of machines)
          if (!machine.away)
            void machine.engine
              .call("harnesses.limits", { read: true })
              .catch(() => undefined)
      }}
    >
      <PopoverTrigger
        render={
          <button
            type="button"
            aria-label={`Usage limits: ${words}`}
            title={words}
            className={cn(
              "flex h-6 items-center gap-1.5 rounded-control px-2 text-meta text-muted-foreground tabular-nums outline-none hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 data-popup-open:bg-muted data-popup-open:text-foreground",
              staleOf(share.best, now) && "opacity-50"
            )}
          />
        }
      >
        <Look
          look={look}
          share={share.share}
          rooms={roomsOf(limits, now)}
          warn={warn}
        />
        {someOut(limits, now) && (
          <span
            className="-ml-0.5 size-1.5 shrink-0 rounded-full bg-warning"
            aria-hidden="true"
          />
        )}
      </PopoverTrigger>
      <PopoverContent className="max-h-[min(36rem,80vh)] w-[min(340px,calc(100vw-2rem))] gap-0 p-0">
        <PopoverTitle className="sr-only">Usage limits</PopoverTitle>
        <Card
          engine={engine}
          machines={machines}
          hereAway={hereAway}
          own={live.view}
          all={all}
          now={now}
          error={error}
          onUsage={() => {
            setOpen(false)
            run("harnesses.usage")
          }}
        />
        <div className="flex flex-col border-t border-border p-1.5 pt-0.5">
          <WidgetFoot
            widget="harnesses.limits"
            onLeave={() => setOpen(false)}
          />
        </div>
      </PopoverContent>
    </Popover>
  )
  return (
    <>
      {followed}
      {card}
    </>
  )
}

/** What the popover shows, there only while it is open: what the days
 * counted goes with it. */
function Card({
  engine,
  machines,
  hereAway,
  own,
  all,
  now,
  error,
  onUsage,
}: {
  engine: Engine
  machines: readonly WidgetMachine[]
  hereAway: boolean
  /** This machine's limits, and every machine's. */
  own: LimitsNow
  all: ReturnType<typeof limitsAcross>
  now: number
  error: string | undefined
  onUsage: () => void
}) {
  // Beside a spent account, what the modules say waits on it: Threads'
  // "Move all" (ADR 0078, decision 7).
  const fills = useSlot("limits.account")
  const [last, setLast] = useState<{
    engine: Engine
    machines: readonly WidgetMachine[]
    hereAway: boolean
    day?: Counted
    week?: Counted
  }>()
  const used =
    last?.engine === engine &&
    last.machines === machines &&
    last.hereAway === hereAway
      ? last
      : undefined
  useEffect(() => {
    let stopped = false
    const over = (period: "24h" | "7d") =>
      lastOf(period, engine, machines, Date.now(), hereAway).catch(
        () => undefined
      )
    void Promise.all([over("24h"), over("7d")]).then(([day, week]) => {
      if (!stopped) setLast({ engine, machines, hereAway, day, week })
    })
    return () => {
      stopped = true
    }
  }, [engine, machines, now, hereAway])
  const limits = all.live.state === "ready" ? all.live.view.limits : []
  const groups = limitGroups(undefined, limits, now, localOf)
  const week = used?.week
  const spentOf = useMemo(() => week && spentBy(distinct(week.rows)), [week])
  // With one machine its rows keep the IDs of the machine.
  const spent = (id: string) =>
    spentOf?.(
      (all.same.get(id) ?? [id]).map((one) =>
        machines.length ? one : localOf(one)
      )
    )
  return (
    <>
      {/* The sums and the way to the page stay in sight. */}
      <div className="min-h-0 flex-1 overflow-y-auto">
        {groups.map((group) => (
          <section
            key={group.id}
            aria-label={group.title}
            className="border-t border-border px-4 py-3 first-of-type:border-t-0"
          >
            <h3 className="mb-1 flex items-baseline gap-2">
              <Dot colour={colourOf(group.id)} />
              <span className="truncate font-medium">{group.title}</span>
              <span className="truncate text-meta text-muted-foreground">
                {group.plan}
              </span>
              <span className="ml-auto shrink-0 text-meta text-muted-foreground">
                {group.window}
              </span>
            </h3>
            {group.accounts.map((entry) => {
              const [machine, local] = ofId(entry.id)
              const other = machines.find((m) => m.name === machine)
              const away = other ? other.away : hereAway
              const out = outOf(entry.limits, now)
              const total = spent(entry.id)
              return (
                <Fragment key={entry.id}>
                  <AccountLine
                    entry={entry}
                    group={group}
                    machines={machines.length ? all.origins.get(entry.id) : []}
                    twice={
                      group.accounts.filter((a) => a.name === entry.name)
                        .length > 1
                    }
                    away={away}
                    now={now}
                    warn={all.warnings.get(entry.id) ?? own.warn}
                    more={
                      <>
                        {!!total?.requests && (
                          <Fact name="Last 7 days">
                            {costWords(total)}
                            {total.unpriced > 0 &&
                              !unpriced(total) &&
                              " · Partial"}
                          </Fact>
                        )}
                        {away && (
                          <Fact name="Machine away">
                            {other?.asOf === undefined
                              ? "last known limits"
                              : `as of ${clock(other.asOf, now)}`}
                          </Fact>
                        )}
                      </>
                    }
                  />
                  {/* What waits on it is this machine's to move. */}
                  {out &&
                    !other &&
                    !hereAway &&
                    fills.map(({ id, Fill }) => (
                      <Fill
                        key={id}
                        engine={engine}
                        account={local}
                        limits={own.limits}
                        now={now}
                      />
                    ))}
                </Fragment>
              )
            })}
          </section>
        ))}
      </div>
      {error && (
        <p
          role="alert"
          className="border-t border-border px-4 py-2 text-meta text-muted-foreground"
        >
          {error}
        </p>
      )}
      <Foot
        read={readAtOf(limits)}
        day={used?.day}
        week={used?.week}
        now={now}
        onUsage={onUsage}
      />
    </>
  )
}

/** The widget in the look the Person picked (ADR 0055, decision 2). */
export function Look({
  look,
  share,
  rooms,
  warn,
}: {
  look: LimitsLook
  share: number
  rooms: readonly Room[]
  warn: number
}) {
  const loud = toneOf(share, warn)
  const shown = percent(share)
  switch (look) {
    case "meter":
      return (
        <>
          <span
            className={cn(
              "relative h-1 w-6 overflow-hidden rounded-full bg-foreground/10",
              loud
            )}
            aria-hidden="true"
          >
            <span
              className="absolute inset-y-0 left-0 rounded-full bg-current"
              style={{ width: `${share}%` }}
            />
          </span>
          <span className={loud}>{shown}</span>
        </>
      )
    case "number":
      return <span className={loud}>{shown}</span>
    case "providers":
      return rooms.map((room, i) => (
        <span key={room.harness} className="flex items-center gap-1.5">
          {i > 0 && <span className="text-muted-foreground/60">·</span>}
          <span className="text-muted-foreground/70">
            {shortName(room.harness)}
          </span>
          <span className={toneOf(room.share, warn)}>
            {percent(room.share)}
          </span>
        </span>
      ))
    case "icon":
      return <GaugeIcon className={cn("size-4", loud)} aria-hidden="true" />
  }
}

/** What each of the last 7 days cost: how the days compare, not how much. */
function Days({ usage }: { usage: Counted }) {
  const rows = distinct(usage.rows)
  const keys = new Map(rows.map((row) => [row.harness, "all"]))
  const days = daysOf(rows, keys, COST, usage.since, usage.until)
  const most = Math.max(...days.map((day) => day.all ?? 0))
  if (!most) return null
  return (
    <span
      role="img"
      aria-label="Cost of each of the last 7 days"
      title="Cost of each of the last 7 days"
      className="flex h-5 items-end gap-0.5"
    >
      {days.map(({ day, all }) => (
        <i
          key={day}
          className="min-h-0.5 w-1.5 rounded-full bg-foreground/35 last:bg-foreground/80"
          style={{ height: `${((all ?? 0) / most) * 100}%` }}
        />
      ))}
    </span>
  )
}

/** Usage over the last 24 hours, when the limits were read, and the way to the Pane. */
function Foot({
  read,
  day: usage,
  week,
  now,
  onUsage,
}: {
  /** When the limits were read. */
  read: number | undefined
  day: Counted | undefined
  week: Counted | undefined
  now: number
  onUsage: () => void
}) {
  const day = lastDayWords(usage)
  return (
    <div className="flex items-center justify-between gap-3 border-t border-border px-4 py-2.5 text-meta text-muted-foreground/70">
      <div className="flex min-w-0 flex-col tabular-nums">
        {day && <span>{day}</span>}
        {read !== undefined && (
          <span title={fullDate(read)}>Read {readAge(read, now)}</span>
        )}
      </div>
      {week && <Days usage={week} />}
      <button
        type="button"
        className="shrink-0 rounded-small font-medium text-foreground outline-none hover:underline hover:underline-offset-3 focus-visible:ring-3 focus-visible:ring-ring/50"
        onClick={onUsage}
      >
        Usage →
      </button>
    </div>
  )
}
