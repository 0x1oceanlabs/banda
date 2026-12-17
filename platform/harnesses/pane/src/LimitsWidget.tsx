/**
 * The usage limits on the bar, the widget `harnesses.limits` (ADR 0043;
 * ADR 0055): the room left of the best account of each Harness, in the
 * look the Person picked. A click shows each account's limits; in the old
 * window a right click picks the look.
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
 *                    and `harnesses.usage` for today's usage; each
 *                    account's Emblem (`useHarnesses`)
 *         writtenIn  the look as the file says it (`look.ts`): on a new
 *                    one, read again
 *         picked     why the file refused a look the menu picked
 *         Here       whether the new window is drawn: there the look is
 *                    picked in Edit bar, which the card's end leads to,
 *                    and it has no menu of its own (#3926)
 *         Slot       `limits.account`: what the modules put beside a
 *                    spent account, as Threads' "Move all"
 *   draws nothing until a Harness has a window; else the share spent of
 *         the fullest best account, as an icon, a meter and share, a
 *         share, or each Harness's share, in `--warning` from `warn`
 *         and `--destructive` when spent; a dot while an account is out
 *         and another of its Harness has room; faint while the last read
 *         failed and the last good one is over half an hour old. The
 *         popover: each account by Harness, with its Emblem, its windows
 *         and their pace, and the Slot's fill beside a spent one; this
 *         machine's first, then each other machine's under its name and
 *         icon, dim "as of 14:02" while it is away; today's usage on
 *         this machine, when the limits were read, and Usage →
 *   runs  `harnesses.limits.look` from the right click's menu;
 *         `harnesses.usage` from Usage →, which opens the Usage Pane
 */
import type {
  Limits,
  LimitsLook,
  LimitsNow,
  LimitWindow,
  UsageNow,
} from "@banda/contract/harnesses"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
} from "@banda/ui/components/context-menu"
import {
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
} from "@banda/ui/components/dropdown-menu"
import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import {
  READ_AGAIN,
  useMachineLive,
  type Source,
} from "@banda/ui/hooks/use-live"
import { useNow } from "@banda/ui/hooks/use-now"
import { useHarnesses } from "@banda/ui/hooks/use-harnesses"
import { Emblem, emblemOf, type EmblemOf } from "@banda/ui/components/emblem"
import { clock, type Here, useHere, useRun } from "@banda/core/react"
import { WidgetFoot } from "@banda/ui/components/widget-foot"
import { MachineMark } from "@banda/ui/components/machine-icon"
import { cn } from "@banda/ui/lib/utils"
import { useLook } from "@banda/ui/lib/look"
import { MINUTE, ago, fullDate, problem } from "@banda/ui/lib/words"
import type { WidgetMachine, WidgetProps } from "@banda/ui/module"
import { useSlot } from "@banda/ui/slots"
import type { Engine } from "@banda/contract"
import { GaugeIcon } from "lucide-react"
import { useCallback, useEffect, useMemo, useState } from "react"
import {
  type Room,
  backWords,
  elapsedOf,
  fullestOf,
  harnessName,
  harnessOf,
  mostRoomOf,
  onceOf,
  paceWords,
  readAtOf,
  resetWords,
  roomsOf,
  shareOf,
  shortName,
  someOut,
  staleOf,
  todayWords,
  toneOf,
  tooltipOf,
  usedOf,
} from "./limits"
import { LOOKS, picked, writtenIn } from "./look"

/** Whether the new window is drawn here. */
const nextOf = (here: Here) => here.next

/** A share's colour on the bar: the bar's own until `warn`. */
function loudOf(used: number, warn: number): string | undefined {
  return used >= warn ? toneOf(used, warn) : undefined
}

/** A machine's limits as last read, kept current: its snapshot and its
 * event log, and the snapshot again each `round`, as a change to
 * harnesses.toml (reading off among them) produces no limits event. */
function useLimits(engine: Engine, round: number) {
  const source = useMemo<Source<LimitsNow>>(
    () => ({
      read: () => engine.call("harnesses.limits", {}),
      filter: { module: "harnesses", kinds: ["limits_changed"] },
      apply: () => READ_AGAIN,
    }),
    [engine]
  )
  return useMachineLive(engine, source, round)
}

/** Another machine's limits, told to the widget as they are read: it
 * draws nothing. What it told last stands while the machine is away. */
function Theirs({
  machine,
  round,
  onLimits,
}: {
  machine: WidgetMachine
  round: number
  onLimits: (name: string, limits: readonly Limits[] | undefined) => void
}) {
  const live = useLimits(machine.engine, round)
  const limits = live.state === "ready" ? live.view.limits : undefined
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
  const next = useHere(nextOf)
  const [round, setRound] = useState(0)
  const now = useNow(MINUTE)
  const live = useLimits(engine, now + round)
  const [theirs, setTheirs] = useState<ReadonlyMap<string, readonly Limits[]>>(
    new Map()
  )
  const onLimits = useCallback(
    (name: string, limits: readonly Limits[] | undefined) =>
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
  const [usage, setUsage] = useState<UsageNow>()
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
  const [own = [], ...others] = onceOf([
    live.view.limits,
    ...machines.map((machine) => theirs.get(machine.name) ?? []),
  ])
  const limits = [own, ...others].flat()
  const share = shareOf(limits, now)
  if (!share) return <>{followed}</>
  const words = tooltipOf(limits, now)
  const pick = (one: LimitsLook) => run("harnesses.limits.look", { look: one })
  const room = mostRoomOf(limits, now)
  const card = (
    <Popover
      open={open}
      onOpenChange={(opening) => {
        setOpen(opening)
        if (!opening) return
        setError(undefined)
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
        void engine
          .call("harnesses.usage", {})
          .then(setUsage)
          .catch(() => setUsage(undefined))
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
            className="-ml-0.5 size-[5px] shrink-0 rounded-full bg-warning"
            aria-hidden="true"
          />
        )}
      </PopoverTrigger>
      <PopoverContent className="max-h-[min(36rem,80vh)] w-[min(340px,calc(100vw-2rem))] gap-0 overflow-y-auto p-0">
        <PopoverTitle className="sr-only">Usage limits</PopoverTitle>
        <Accounts
          engine={engine}
          limits={own}
          room={room}
          now={now}
          warn={warn}
          spent
        />
        {machines.map((machine, i) =>
          others[i]?.length ? (
            <section
              key={machine.name}
              aria-label={machine.named.name}
              className={cn(
                "border-t border-border first-of-type:border-t-0",
                machine.away && "opacity-60"
              )}
            >
              <h3 className="flex items-center gap-2 px-4 pt-3 text-meta text-muted-foreground">
                <MachineMark named={machine.named} form="full" />
                {machine.away && machine.asOf !== undefined && (
                  <span className="text-muted-foreground/70">
                    as of {clock(machine.asOf, now)}
                  </span>
                )}
              </h3>
              <Accounts
                engine={machine.engine}
                limits={others[i]}
                room={room}
                now={now}
                warn={warn}
              />
            </section>
          ) : null
        )}
        {error && (
          <p
            role="alert"
            className="border-t border-border px-4 py-2 text-meta text-muted-foreground"
          >
            {error}
          </p>
        )}
        <Foot
          limits={limits}
          usage={usage}
          now={now}
          onUsage={() => {
            setOpen(false)
            run("harnesses.usage")
          }}
        />
        {next && (
          <div className="flex flex-col border-t border-border p-1.5 pt-0.5">
            <WidgetFoot
              widget="harnesses.limits"
              onLeave={() => setOpen(false)}
            />
          </div>
        )}
      </PopoverContent>
    </Popover>
  )
  return (
    <>
      {followed}
      {next ? (
        card
      ) : (
        <ContextMenu>
          <ContextMenuTrigger className="flex">{card}</ContextMenuTrigger>
          <ContextMenuContent className="min-w-48">
            <DropdownMenuGroup>
              <DropdownMenuLabel>Show the limits as</DropdownMenuLabel>
              <DropdownMenuRadioGroup
                value={look}
                onValueChange={(next: LimitsLook) => pick(next)}
              >
                {LOOKS.map((one) => (
                  <DropdownMenuRadioItem
                    key={one.look}
                    value={one.look}
                    closeOnClick
                  >
                    {one.words}
                  </DropdownMenuRadioItem>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuGroup>
          </ContextMenuContent>
        </ContextMenu>
      )}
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
  const loud = loudOf(share, warn)
  const shown = `${Math.round(share)}%`
  switch (look) {
    case "meter":
      return (
        <>
          <span
            className={cn(
              "relative h-[3px] w-[22px] overflow-hidden rounded-full bg-foreground/10",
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
          <span className={loudOf(room.share, warn)}>
            {Math.round(room.share)}%
          </span>
        </span>
      ))
    case "icon":
      return <GaugeIcon className={cn("size-4", loud)} aria-hidden="true" />
  }
}

/** A machine's accounts, by Harness (ADR 0055, decision 3), on its
 * `engine`. */
function Accounts({
  engine,
  limits,
  room,
  now,
  warn,
  spent = false,
}: {
  engine: Engine
  limits: readonly Limits[]
  /** The accounts with the most room, over every machine. */
  room: ReadonlySet<Limits>
  now: number
  warn: number
  /** Beside a spent account goes what the modules say waits on it: on
   * this machine's alone, whose Threads it would move. */
  spent?: boolean
}) {
  const views = useHarnesses(engine)
  const harnesses = [...new Set(limits.map(harnessOf))]
  return harnesses.flatMap((harness) =>
    limits
      .filter((each) => harnessOf(each) === harness)
      .map((each) => (
        <Account
          key={each.harness}
          engine={engine}
          all={limits}
          limits={each}
          emblem={emblemOf(views, each.harness, each.name)}
          mostRoom={room.has(each)}
          now={now}
          warn={warn}
          spent={spent}
        />
      ))
  )
}

function Account({
  engine,
  all,
  limits,
  emblem,
  mostRoom,
  now,
  warn,
  spent,
}: {
  engine: Engine
  /** Every account's limits, for what fills a spent one's Slot. */
  all: readonly Limits[]
  limits: Limits
  /** The account's emblem, as the composer's chip and the picker show it
   * (ADR 0093, decision 1). */
  emblem: EmblemOf
  mostRoom: boolean
  now: number
  warn: number
  spent: boolean
}) {
  const out = limits.windows.length > 0 && fullestOf(limits, now) >= 100
  // Beside a spent account, what the modules say waits on it: Threads'
  // "Move all" (ADR 0078, decision 7).
  const fills = useSlot("limits.account")
  const pace = limits.windows
    .map((w) => paceWords(w, now))
    .find((words) => words !== undefined)
  // A Harness's own entry is named by it already: "Codex", not "Codex Codex".
  const harness = harnessName(limits)
  const what = [harness === limits.name ? undefined : harness, limits.plan]
    .filter(Boolean)
    .join(" · ")
  return (
    <section
      aria-label={limits.name}
      className="flex flex-col border-t border-border px-4 py-3.5 first-of-type:border-t-0"
    >
      <div className="mb-2 flex items-center gap-2">
        <span className="flex min-w-0 items-center gap-2">
          <Emblem of={emblem} named nameClassName="truncate font-medium" />
        </span>
        <span
          className="truncate text-meta text-muted-foreground/70"
          title={limits.email}
        >
          {what}
        </span>
        {out ? (
          <span className="ml-auto shrink-0 text-meta text-destructive">
            {backWords(limits, now)}
          </span>
        ) : (
          mostRoom && (
            <span className="ml-auto shrink-0 text-meta text-muted-foreground">
              most room
            </span>
          )
        )}
      </div>
      {limits.windows.slice(0, 2).map((w) => (
        <WindowRow key={w.id} window={w} now={now} warn={warn} />
      ))}
      {pace && <p className="mt-2 text-meta text-warning">{pace}</p>}
      {limits.note && (
        <p className="text-meta text-muted-foreground">{limits.note}</p>
      )}
      {limits.failed && (
        <p
          className="mt-1 text-meta text-muted-foreground"
          title={fullDate(limits.failed.at)}
        >
          {limits.failed.why}
        </p>
      )}
      {out &&
        spent &&
        fills.map(({ id, Fill }) => (
          <Fill
            key={id}
            engine={engine}
            account={limits.harness}
            limits={all}
            now={now}
          />
        ))}
    </section>
  )
}

function WindowRow({
  window,
  now,
  warn,
}: {
  window: LimitWindow
  now: number
  warn: number
}) {
  const used = usedOf(window, now)
  const elapsed = elapsedOf(window, now)
  const loud = loudOf(used, warn)
  return (
    <div
      className="grid h-5 grid-cols-[56px_1fr_34px] items-center gap-2.5 text-meta"
      title={`${window.label}: ${resetWords(window, now)}${window.resets_at === undefined ? "" : `, ${fullDate(window.resets_at)}`}`}
    >
      <span className="truncate text-muted-foreground">{window.label}</span>
      <div
        className="relative h-1 rounded-full bg-foreground/10"
        role="meter"
        aria-label={`${window.label} used`}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={used}
      >
        <div
          className={cn(
            "absolute inset-y-0 left-0 rounded-full",
            used >= 100
              ? "bg-destructive"
              : used >= warn
                ? "bg-warning"
                : "bg-foreground/85"
          )}
          style={{ width: `${used}%` }}
        />
        {elapsed !== undefined && used < 100 && (
          <span
            className="absolute -top-[3px] h-2.5 w-px bg-muted-foreground/70"
            style={{ left: `${elapsed}%` }}
            title={`Even pace: ${Math.round(elapsed)}% used by now`}
          />
        )}
      </div>
      <span className={cn("text-right tabular-nums", loud)}>
        {Math.round(used)}%
      </span>
    </div>
  )
}

/** Today's usage, when the limits were read, and the way to the Pane. */
function Foot({
  limits,
  usage,
  now,
  onUsage,
}: {
  limits: readonly Limits[]
  usage: UsageNow | undefined
  now: number
  onUsage: () => void
}) {
  const today = todayWords(usage)
  const read = readAtOf(limits)
  const since = read === undefined ? undefined : ago(read, now)
  return (
    <div className="flex items-center justify-between gap-3 border-t border-border px-4 py-2.5 text-meta text-muted-foreground/70">
      <div className="flex min-w-0 flex-col tabular-nums">
        {today && <span className="truncate">{today}</span>}
        {read !== undefined && (
          <span title={fullDate(read)}>
            Read {since}
            {since === "now" ? "" : " ago"}
          </span>
        )}
      </div>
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
