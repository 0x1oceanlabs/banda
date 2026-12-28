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
 *         the fullest best account, as a ring, a gauge, a meter and
 *         share, a share, or each Harness's share, with no colour until
 *         it asks something of the Person (ADR 0223): `--warning` from
 *         `warn` where it runs out before its reset, `--destructive`
 *         while a Harness has no account with room; faint while the last
 *         read failed and the last good one is over half an hour old. The
 *         popover (ADR 0223, decision 4): what is out or about to be, in
 *         words; each Harness with a line for each of its accounts with
 *         limits on any machine (`LimitRow`), dim while its machine is away,
 *         and the Slot's fill under a spent one of this machine; usage over
 *         the last 24 hours on all machines, Usage → and the widget's
 *         settings
 *   runs  `harnesses.usage` from Usage →, which opens the Usage Pane
 */
import type { LimitsLook, LimitsNow } from "@banda/contract/harnesses"
import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { useLimitsLive } from "@banda/ui/hooks/use-starts-on"
import { Fact } from "./AccountLine"
import { LimitRow } from "./LimitRow"
import { lastOf, localOf, machinesOf, ofId } from "./across"
import { limitsAcross, type LimitsReading, type Seen } from "./readings"
import {
  type Counted,
  type Sum,
  costWords,
  distinct,
  spentBy,
  lastDayWords,
  unpriced,
} from "./usage"
import { useNow } from "@banda/ui/hooks/use-now"
import { clock, useMachines, useRun } from "@banda/core/react"
import { ScrollArea } from "@banda/ui/components/scroll-area"
import { WidgetGear } from "@banda/ui/components/widget-foot"
import { cn } from "@banda/ui/lib/utils"
import { useLook } from "@banda/ui/lib/look"
import { MINUTE, problem } from "@banda/ui/lib/words"
import type { WidgetMachine, WidgetProps } from "@banda/ui/module"
import { useSlot } from "@banda/ui/slots"
import type { Engine } from "@banda/contract"
import { Emblem, emblemOf } from "@banda/ui/components/emblem"
import { RingMeter } from "@banda/ui/components/ring-meter"
import { GaugeIcon } from "lucide-react"
import {
  Fragment,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import {
  type Entry,
  type Room,
  type Row,
  limitGroups,
  linesOf,
  noticesOf,
  roomsOf,
  shareOf,
  shortName,
  staleOf,
  percent,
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
  const popup = useRef<HTMLDivElement>(null)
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
  const rooms = roomsOf(limits, now)
  const share = shareOf(rooms)
  if (!share) return <>{followed}</>
  const words = tooltipOf(rooms, now)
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
            aria-label={`Usage limits: ${words.replaceAll("\n", ", ")}`}
            title={words}
            className={cn(
              "flex h-6 items-center gap-1.5 rounded-control px-2 text-meta text-muted-foreground tabular-nums outline-none hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 data-popup-open:bg-muted data-popup-open:text-foreground",
              staleOf(share.best, now) && "opacity-50"
            )}
          />
        }
      >
        <Look
          look={live.view.ring ? "ring" : live.view.look}
          room={share}
          rooms={rooms}
        />
      </PopoverTrigger>
      {/* The focus is the card's, not its first line's: that would be drawn
          as picked. */}
      <PopoverContent ref={popup} initialFocus={popup}>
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
          onLeave={() => setOpen(false)}
        />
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
  onLeave,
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
  onLeave: () => void
}) {
  const day = useLast("24h", engine, machines, hereAway, now)
  // Told in an opened line alone: once each time the popover opens.
  const week = useLast("7d", engine, machines, hereAway)
  const limits = all.live.state === "ready" ? all.live.view.limits : []
  /** Where an account is: another machine or this one, and its ID there. */
  const placeOf = ({ id }: Entry) => {
    const [name, local] = ofId(id)
    const other = machines.find((m) => m.name === name)
    // Its machines' names, said where the Window shows several.
    const on = machines.length > 0 ? (all.origins.get(id) ?? []) : []
    const away = other ? other.away : hereAway
    return { machine: on[0], on, other, local, away }
  }
  const groups = linesOf(
    limitGroups(undefined, limits, now, localOf),
    now,
    placeOf
  )
  const notices = noticesOf(groups, now)
  // The column's word, over the first lines that have a heading; with none
  // it has a line of its own.
  const captioned = groups.find(({ rows }) => rows.length > 1)
  const spentOf = useMemo(() => week && spentBy(distinct(week.rows)), [week])
  // With one machine its rows keep the IDs of the machine.
  const spent = (entries: readonly Entry[]) =>
    spentOf?.(
      entries
        .flatMap(({ id }) => all.same.get(id) ?? [id])
        .map((one) => (machines.length ? one : localOf(one)))
    )
  return (
    <>
      {notices.length > 0 && (
        <div className="flex flex-col gap-1 border-b border-border pb-2">
          {notices.map(({ call, words }) => (
            <p key={words} className="flex gap-2">
              <span
                aria-hidden
                className={cn(
                  "mt-1.5 size-1.5 shrink-0 rounded-full bg-current",
                  TONES[call]
                )}
              />
              {words}
            </p>
          ))}
        </div>
      )}
      {/* The words over it and the foot stay in sight. Wider by the lines'
          own inset, so a line's hover is not cut. */}
      <ScrollArea
        stop={false}
        className="-mx-2 flex max-h-[min(24rem,max(6rem,calc(var(--available-height)-9rem)))] min-h-0 flex-col *:data-[slot=scroll-area-viewport]:min-h-0"
      >
        <div className="flex flex-col gap-2 px-2">
          {!captioned && (
            <p className="flex justify-between text-meta text-muted-foreground">
              <span>Limits</span>
              <span>resets</span>
            </p>
          )}
          {groups.map((group) => (
            <Group
              key={group.id}
              engine={engine}
              placeOf={placeOf}
              own={own}
              group={group}
              caption={captioned === group}
              spent={spent}
              now={now}
            />
          ))}
        </div>
      </ScrollArea>
      {error && (
        <p role="alert" className="text-meta text-muted-foreground">
          {error}
        </p>
      )}
      <Foot day={day} onUsage={onUsage} onLeave={onLeave} />
    </>
  )
}

/** What `period` counted on every machine, read again as `round` moves;
 * none until it is read, and none of other machines than these. */
function useLast(
  period: "24h" | "7d",
  engine: Engine,
  machines: readonly WidgetMachine[],
  hereAway: boolean,
  round = 0
): Counted | undefined {
  const [last, setLast] = useState<{
    engine: Engine
    machines: readonly WidgetMachine[]
    hereAway: boolean
    counted?: Counted
  }>()
  useEffect(() => {
    let stopped = false
    void lastOf(period, engine, machines, Date.now(), hereAway)
      .catch(() => undefined)
      .then((counted) => {
        if (!stopped) setLast({ engine, machines, hereAway, counted })
      })
    return () => {
      stopped = true
    }
  }, [period, engine, machines, hereAway, round])
  return last?.engine === engine &&
    last.machines === machines &&
    last.hereAway === hereAway
    ? last.counted
    : undefined
}

/** One Harness in the popover: a line for each account with limits, under
 * its name where there are several. */
function Group({
  engine,
  placeOf,
  own,
  group: { id, title, rows },
  caption,
  spent,
  now,
}: {
  engine: Engine
  placeOf: (entry: Entry) => {
    on: readonly string[]
    other?: WidgetMachine
    local: string
    away: boolean
  }
  own: LimitsNow
  group: { id: string; title: string; rows: readonly Row[] }
  /** Whether its heading says what the lines' last column is. */
  caption: boolean
  /** What an account spent in the last seven days, once read. */
  spent: (entries: readonly Entry[]) => Sum | undefined
  now: number
}) {
  // Beside a spent account, what the modules say waits on it: Threads'
  // "Move all" (ADR 0078, decision 7).
  const fills = useSlot("limits.account")
  const alone = rows.length === 1
  const emblem = (
    // Graphite: a colour here would only be one more.
    <Emblem of={{ ...emblemOf([], id, title), colour: 4 }} />
  )
  return (
    <section aria-label={title}>
      {!alone && (
        <h3 className="flex h-6 items-center gap-2">
          <span aria-hidden className="flex size-4 shrink-0">
            {emblem}
          </span>
          <span className="min-w-0 flex-1 truncate font-medium">{title}</span>
          {caption && (
            <span className="text-meta text-muted-foreground">resets</span>
          )}
        </h3>
      )}
      {rows.map((row) => {
        const places = row.entries.map(placeOf)
        const away = places.every((place) => place.away)
        const here = places.find(({ other, away }) => !other && !away)
        const { other } = places[0]!
        const total = spent(row.entries)
        return (
          // Whichever of them was read last: an opened line stays open.
          <Fragment
            key={JSON.stringify(row.entries.map((entry) => entry.id).sort())}
          >
            <LimitRow
              row={row}
              emblem={alone && emblem}
              machines={[...new Set(places.flatMap(({ on }) => on))]}
              away={away}
              now={now}
              more={
                <>
                  {!!total?.requests && (
                    <Fact name="Last 7 days">
                      {costWords(total)}
                      {total.unpriced > 0 && !unpriced(total) && "+"}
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
            {row.call === 2 &&
              here &&
              fills.map(({ id, Fill }) => (
                <Fill
                  key={id}
                  engine={engine}
                  account={here.local}
                  limits={own.limits}
                  now={now}
                />
              ))}
          </Fragment>
        )
      })}
    </section>
  )
}

/** The colour of what a Harness asks (ADR 0223, decision 2). */
const TONES = [undefined, "text-warning", "text-destructive"] as const

/** The widget in the look the Person picked (ADR 0055, decision 2). */
export function Look({
  look,
  room: { share, call },
  rooms,
}: {
  look: LimitsLook
  room: Room
  rooms: readonly Room[]
}) {
  const loud = TONES[call]
  const shown = percent(share)
  switch (look) {
    // The spark says whose limits fill it, AI's: a bare ring reads as
    // loading, and a bolt is the composer's fast mode. Lucide's spark has
    // thin arms, which at this size are a plus.
    case "ring":
      return (
        <span
          className={cn("relative grid size-4.5 place-items-center", loud)}
          aria-hidden="true"
        >
          <RingMeter thin value={share} className="size-full" />
          <svg viewBox="0 0 24 24" className="absolute size-2.5 fill-current">
            <path d="M12 0Q15 9 24 12Q15 15 12 24Q9 15 0 12Q9 9 12 0z" />
          </svg>
        </span>
      )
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
          <span className={TONES[room.call]}>{percent(room.share)}</span>
        </span>
      ))
    case "icon":
      return <GaugeIcon className={cn("size-4", loud)} aria-hidden="true" />
  }
}

/** Usage over the last 24 hours, the way to the Pane, and to the widget's
 * settings. */
function Foot({
  day,
  onUsage,
  onLeave,
}: {
  day: Counted | undefined
  onUsage: () => void
  onLeave: () => void
}) {
  return (
    <div className="flex items-center gap-2 border-t border-border pt-2 text-meta text-muted-foreground">
      <span className="min-w-0 flex-1 truncate tabular-nums">
        {lastDayWords(day)}
      </span>
      <button
        type="button"
        className="shrink-0 rounded-small font-medium text-foreground outline-none hover:underline hover:underline-offset-3 focus-visible:ring-3 focus-visible:ring-ring/50"
        onClick={onUsage}
      >
        Usage →
      </button>
      <WidgetGear widget="harnesses.limits" onLeave={onLeave} />
    </div>
  )
}
