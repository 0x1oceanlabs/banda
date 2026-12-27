/**
 * A usage limit is a pause, not a failure (ADR 0078, decision 6; ADR 0093,
 * decision 8): the turn's red line becomes a card that names the account,
 * its window and its reset, and offers the ways on, as the accounts
 * mockup has it. Each goes on with the stopped turn on the new account.
 * Banda never takes one by itself (decision 7). An account that is stopped
 * itself, on hold or for its billing, has no reset: its card says what its
 * Harness said, and offers to try again (#5574).
 */
import { type ReactNode, useState } from "react"
import type { TurnView } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { Emblem } from "@banda/ui/components/emblem"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { clock } from "@banda/core/react"
import { left } from "@banda/ui/lib/words"
import { cn } from "@banda/ui/lib/utils"
import {
  ChevronDownIcon,
  MoreHorizontalIcon,
  RotateCcwIcon,
  SettingsIcon,
  WorkflowIcon,
} from "lucide-react"
import {
  harnessTitle,
  useAccounts,
  useHarnesses,
} from "@banda/ui/hooks/use-harnesses"
import { MoveConfirm } from "../composer/Moves"
import { WhoMenu } from "../composer/WhoPicker"
import type { WhoGroup } from "../composer/who"
import { harnessName } from "../harnesses"
import { useThreadAround } from "../thread/context"
import { moveAll, useWaitingOn } from "../thread/move-all"
import type { stopWords } from "../thread/starts-on"
import {
  accountsOn,
  keptBy,
  type Move,
  type Moves,
  type OtherModel,
  SAME,
  waysOn,
} from "../thread/moves"

type Stop = ReturnType<typeof stopWords>

export function LimitCard({
  turn,
  stop,
  moves,
  until,
  waits,
  quiet,
  busy,
  now,
}: {
  turn: TurnView
  /** The account itself is stopped: what is said of it. */
  stop: Stop
  moves?: Moves
  /** When the limit resets, still to come; none when it is not said. */
  until?: number
  /** The Thread is put off till the reset, to go on by itself: its Later
   * line above the composer wakes it. */
  waits: boolean
  /** In grey, as an Arc's, whose line above it says the pause (#5644). */
  quiet: boolean
  busy: boolean
  now: number
}) {
  const { acts } = useThreadAround()
  const [accounts, all] = useWaysOn(moves)
  const here = moves?.same.find((move) => move.on)
  const account = here?.harness.name ?? "This account"
  // All of its Tasks go where none of them may be out by its model.
  const whole = moves?.same.filter((move) => !move.partly) ?? []
  const [forEach] = waysOn(whole, [], accounts?.fallback)
  // While it waits, only the first: going on now.
  const ways = waits ? all.slice(0, 1) : all
  // The limit is of the model the Task runs, not of the account.
  const models = moves?.models ?? []
  const spent = models.length > 0 ? spentOf(here?.out?.window) : undefined
  const listed = (suggested: Move | undefined) =>
    moves && (
      <Accounts
        moves={moves}
        suggested={suggested}
        main={models.length === 0}
        from={account}
        title={(of) => harnessTitle(accounts, of)}
        busy={busy}
        onGo={(to) => acts.retryOn(turn, to.harness.id)}
      />
    )
  // "5-hour window · resets at 14:20, in 1h", of what is known.
  const when =
    until === undefined
      ? undefined
      : `resets at ${clock(until, now)}, in ${left(until, now)}`
  const window = spent?.window ?? here?.out?.window
  const said = [window, when].filter(Boolean).join(" · ")
  const about = waits
    ? "The Task is put off till the reset and goes on by itself."
    : `${said ? `${said[0].toUpperCase()}${said.slice(1)}. ` : ""}The turn goes on where it stopped.`
  const title = waits
    ? `Waiting for ${account}'s reset${until === undefined ? "" : ` · goes on at ${clock(until, now)}`}`
    : ranOut(here?.harness.name, "This account", stop?.is, spent?.models)
  return (
    <div
      role="group"
      aria-label={title}
      className={cn(
        "my-1 max-w-160 rounded-card border border-border px-3 pt-2.5 pb-3 text-ui",
        quiet ? "bg-block" : "bg-warning/5"
      )}
    >
      <div className="flex items-center gap-2 font-medium">
        <PauseMark quiet={quiet} />
        {title}
      </div>
      <div className="pl-6 text-meta text-muted-foreground">
        {stop ? (
          <>
            {turn.reason && turn.reason !== `${title}.` && (
              <p className="wrap-anywhere">
                {here
                  ? harnessTitle(accounts, here.harness.harness)
                  : "The Agent"}{" "}
                says: “{turn.reason}”
              </p>
            )}
            <p>{stop.help}</p>
          </>
        ) : (
          <p>{about}</p>
        )}
      </div>
      <div className="mt-2.5 flex flex-wrap items-center gap-1.5 pl-6">
        {here && models.length > 0 && (
          <ModelWay
            models={models}
            waits={waits}
            busy={busy}
            onGo={(model) => acts.retryOn(turn, here.harness.id, model)}
          />
        )}
        {ways.map((move, i) => (
          <span key={move.harness.id} className="inline-flex">
            <WayOn
              move={move}
              from={account}
              main={i === 0 && models.length === 0}
              waits={waits}
              confirm={!move.same && (moves?.confirm ?? true)}
              busy={busy}
              split={i === 0 && moves !== undefined}
              onGo={() => acts.retryOn(turn, move.harness.id)}
            />
            {i === 0 && moves && listed(move)}
          </span>
        ))}
        {/* Every account out: the list still says when each is back. */}
        {ways.length === 0 && moves && listed(undefined)}
        {!waits && until !== undefined && acts.putOff && (
          <Button
            variant="outline"
            size="sm"
            onClick={() => acts.putOff?.(until, true)}
          >
            Wait until {clock(until, now)}
          </Button>
        )}
        {stop && (
          <Button
            variant="outline"
            size="sm"
            disabled={busy}
            // Which wakes the Task too, where it was put off.
            onClick={() =>
              here ? acts.retryOn(turn, here.harness.id) : acts.retry(turn)
            }
          >
            Try again here
          </Button>
        )}
        {(!stop || acts.accounts) && (
          <More
            here={here}
            to={all[0]?.same ? forEach : undefined}
            onRetry={stop ? undefined : () => acts.retry(turn)}
            onAccounts={acts.accounts}
            busy={busy}
          />
        )}
      </div>
      {!waits && (ways.length > 0 || models.length > 0) && (
        <p className="mt-2 pl-6 text-meta text-muted-foreground/80">
          {notesOf(models, ways)}
        </p>
      )}
    </div>
  )
}

/** The accounts of the Thread's machine, not of the device that draws it,
 * and the ways on with their fallback. */
function useWaysOn(moves: Moves | undefined) {
  const accounts = useAccounts(useThreadAround().engine)
  const all = moves && waysOn(moves.same, moves.others, accounts?.fallback)
  return [accounts, all ?? []] as const
}

/** The card's first account to go on with, as words in a line: `turn` goes
 * on there now. Nothing where none has room: another model of its own
 * account is in the card, its Person's to pick (#5570). */
export function GoOnNow({
  turn,
  moves,
  busy,
  children,
}: {
  turn: TurnView
  moves: Moves | undefined
  busy: boolean
  /** What goes before the words, where there are any. */
  children: ReactNode
}) {
  const { acts } = useThreadAround()
  const [, [move]] = useWaysOn(moves)
  const here = moves?.same.find((one) => one.on)
  if (!move) return null
  return (
    <>
      {children}
      <WayOn
        move={move}
        from={here?.harness.name ?? "This account"}
        main
        waits
        inline
        confirm={!move.same && (moves?.confirm ?? true)}
        busy={busy}
        onGo={() => acts.retryOn(turn, move.harness.id)}
      />
    </>
  )
}

/** Every account the Thread may go on with, under the main way's
 * chevron (#3996), as the "who" picker draws them: by Harness, the
 * suggestion first and marked, each with its share spent and what the
 * move keeps; one that is out greyed with its reset. Another Harness's
 * asks first, in the same popover. */
function Accounts({
  moves,
  suggested,
  main,
  from,
  title,
  busy,
  onGo,
}: {
  moves: Moves
  /** The main way on, which the list hangs from; none when every
   * account is out, and the list stands alone. */
  suggested?: Move
  /** That way is the card's main one, and not a model's. */
  main: boolean
  from: string
  /** What a Harness's accounts are grouped under: `Claude Code`. */
  title: (harness: string) => string
  busy: boolean
  onGo: (move: Move) => void
}) {
  const [open, setOpen] = useState(false)
  const [asking, setAsking] = useState<Move>()
  const groups: WhoGroup[] = accountsOn(moves, suggested).map(
    ([harness, rows]) => ({
      title: title(harness),
      rows: rows.map((move) => ({
        move,
        about: move === suggested ? "suggested" : "",
        used: move.out ? undefined : move.fullest,
        warns: false,
        out: move.out && { until: move.out.until },
        idle: busy || move.out !== undefined,
      })),
      note: `${keptBy(rows[0])}.`,
    })
  )
  const go = (move: Move) => {
    setOpen(false)
    onGo(move)
  }
  return (
    <Popover
      open={open}
      onOpenChange={(now) => {
        setOpen(now)
        setAsking(undefined)
      }}
    >
      <PopoverTrigger
        render={
          suggested ? (
            <Button
              variant={main ? "default" : "outline"}
              size="sm"
              className={cn(
                "rounded-l-none px-1.5",
                main ? "border-l border-primary-foreground/25" : "border-l-0"
              )}
              disabled={busy}
              aria-label="Other accounts"
            />
          ) : (
            <Button variant="outline" size="sm" />
          )
        }
      >
        {!suggested && "Accounts"}
        <ChevronDownIcon />
      </PopoverTrigger>
      <PopoverContent align="start" className="w-80 gap-0 rounded-card p-1">
        {asking ? (
          <MoveConfirm
            move={asking}
            from={from}
            onCancel={() => setAsking(undefined)}
            onMove={() => go(asking)}
          />
        ) : (
          <WhoMenu
            groups={groups}
            onPick={({ move }) =>
              !move.same && moves.confirm ? setAsking(move) : go(move)
            }
          />
        )}
      </PopoverContent>
    </Popover>
  )
}

/** Going on in the Task's own session with another model of its account:
 * the one that has room, or a menu of them, by the Harness's own names and
 * in its order. Banda suggests none. */
function ModelWay({
  models,
  waits,
  busy,
  onGo,
}: {
  models: readonly OtherModel[]
  waits: boolean
  busy: boolean
  onGo: (model: OtherModel) => void
}) {
  const [only, ...more] = models
  const goes = `Go on ${waits ? "now " : ""}with`
  if (more.length === 0)
    return (
      <Button
        size="sm"
        className="font-medium"
        disabled={busy}
        onClick={() => onGo(only)}
      >
        {goes} {only.name}
      </Button>
    )
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        disabled={busy}
        render={<Button size="sm" className="font-medium" />}
      >
        {goes} another model
        <ChevronDownIcon />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="min-w-56">
        {models.map((model) => (
          <DropdownMenuItem key={model.value} onClick={() => onGo(model)}>
            {model.name}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** A spent window of some models alone, `Weekly · Fable`: which window it
 * is, and the models. */
function spentOf(label: string | undefined) {
  const [window, ...models] = label?.split(" · ") ?? []
  return { window, models: models.join(" · ") || undefined }
}

/** What the ways on keep, under the buttons: those that stay in the
 * session in one sentence, then each of the others. */
function notesOf(models: readonly OtherModel[], ways: readonly Move[]): string {
  const [model, ...more] = models
  const stay = [
    ...(model ? [more.length > 0 ? "Another model" : model.name] : []),
    ...ways.filter((move) => move.same).map((move) => move.harness.name),
  ]
  const lower = (words: string) => `${words[0].toLowerCase()}${words.slice(1)}.`
  return [
    ...(stay.length > 0 ? [`${stay.join(" and ")}: ${lower(SAME)}`] : []),
    ...ways
      .filter((move) => !move.same)
      .map((move) => `${move.harness.name} ${lower(keptBy(move))}`),
  ].join(" ")
}

/** A limit the Thread went on from: what stopped there, in one quiet
 * line, named by the account the turn ran on, not the one it is on now. */
export function LimitPassed({
  turn,
  stop,
  children,
}: {
  turn: TurnView
  stop: Stop
  children?: ReactNode
}) {
  const { engine } = useThreadAround()
  const harnesses = useHarnesses(engine)
  const account = turn.harness
    ? harnessName(harnesses, turn.harness)
    : undefined
  return (
    <div className="my-1 flex items-center gap-2 text-ui text-muted-foreground">
      <PauseMark quiet />
      {ranOut(account, "The account", stop?.was)}
      {children}
    </div>
  )
}

/** "Work's limit ran out", "Work's Fable limit ran out" where it is of
 * those `models` alone, or what is said of `account` stopped itself:
 * "Work's account is on hold". `one` stands for an account not known. */
function ranOut(
  account: string | undefined,
  one: string,
  stop?: string,
  models?: string
) {
  if (!stop)
    return `${account ?? one}'s ${models ? `${models} ` : ""}limit ran out`
  return `${account ? `${account}'s account` : one} ${stop}`
}

/** The pause sign in the warning's colour: a limit waits, it did not
 * fail. Quiet, once the Thread went on. */
function PauseMark({ quiet }: { quiet?: boolean }) {
  const bar = cn(
    "h-1.5 w-[1.5px]",
    quiet ? "bg-muted-foreground/60" : "bg-warning"
  )
  return (
    <span
      aria-hidden
      className={cn(
        "flex size-4 shrink-0 items-center justify-center gap-0.5 rounded-full border-[1.5px]",
        quiet ? "border-muted-foreground/60" : "border-warning"
      )}
    >
      <span className={bar} />
      <span className={bar} />
    </span>
  )
}

/** A way on: at once to an account of the Thread's Harness, after a word
 * on what goes to another Harness, until the Thread's first handoff. */
function WayOn({
  move,
  from,
  main,
  waits,
  confirm,
  busy,
  split,
  inline,
  onGo,
}: {
  move: Move
  from: string
  main: boolean
  /** A chevron to the other accounts stands right beside it. */
  split?: boolean
  /** Words in a line, with the account under the pointer. */
  inline?: boolean
  /** Said as "now": the Thread waits for the reset otherwise. */
  waits: boolean
  confirm: boolean
  busy: boolean
  onGo: () => void
}) {
  const [asking, setAsking] = useState(false)
  const { harness, fullest } = move
  const words = main
    ? `Go on ${waits ? "now " : ""}with ${harness.name}`
    : harness.name
  const button = inline ? (
    <Button
      variant="link"
      size="xs"
      className="px-0 text-foreground"
      disabled={busy}
      aria-label={words}
      title={words}
      onClick={confirm ? undefined : onGo}
    >
      Go on now
    </Button>
  ) : (
    <Button
      variant={main ? "default" : "outline"}
      size="sm"
      className={cn(main && "font-medium", split && "rounded-r-none")}
      disabled={busy}
      onClick={confirm ? undefined : onGo}
    >
      <Emblem of={harness} />
      {words}
      {fullest !== undefined && (
        <span className="text-meta tabular-nums opacity-60">{fullest}%</span>
      )}
    </Button>
  )
  if (!confirm) return button
  return (
    <Popover open={asking} onOpenChange={setAsking}>
      <PopoverTrigger render={button} />
      <PopoverContent
        side="top"
        align="start"
        className="w-80 gap-0 rounded-card p-1"
      >
        <MoveConfirm
          move={move}
          from={from}
          onCancel={() => setAsking(false)}
          onMove={() => {
            setAsking(false)
            onGo()
          }}
        />
      </PopoverContent>
    </Popover>
  )
}

/** The card's ⋯: try again here, unless the card itself does, move every
 * Thread the limit stopped, and the accounts in Settings. */
function More({
  here,
  to,
  onRetry,
  onAccounts,
  busy,
}: {
  /** The account the Thread is on. */
  here?: Move
  /** The account of the same Harness all of them may move to. */
  to?: Move
  onRetry?: () => void
  onAccounts?: () => void
  busy: boolean
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            className="text-muted-foreground"
            aria-label="More ways on"
          >
            <MoreHorizontalIcon />
          </Button>
        }
      />
      <DropdownMenuContent align="start" className="min-w-56">
        {onRetry && (
          <DropdownMenuItem disabled={busy} onClick={onRetry}>
            <RotateCcwIcon />
            Try again here
          </DropdownMenuItem>
        )}
        {here && to && <MoveAll from={here} to={to} />}
        {onAccounts && (
          <>
            {onRetry && <DropdownMenuSeparator />}
            <DropdownMenuItem onClick={onAccounts}>
              <SettingsIcon />
              Accounts…
            </DropdownMenuItem>
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** "Move all N Threads of Work to Personal", read as the menu opens;
 * nothing while this Thread alone waits. */
function MoveAll({ from, to }: { from: Move; to: Move }) {
  const { engine } = useThreadAround()
  const waiting = useWaitingOn(engine, from.harness.id)
  if (waiting.length < 2) return null
  return (
    <DropdownMenuItem
      onClick={() => void moveAll(engine, waiting, to.harness.id)}
    >
      <WorkflowIcon />
      Move all {waiting.length} Tasks of {from.harness.name} to{" "}
      {to.harness.name}
    </DropdownMenuItem>
  )
}
