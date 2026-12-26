/**
 * The updates widget on the bar's right (ADR 0131, decision 1; ADR 0119;
 * ADR 0072): one widget over this window's app and every machine the
 * window shows. The bar has its icon alone, one state over them
 * all: red when something failed, a dot when something is ready,
 * the ring while it downloads, a clock while it waits for Agents, else a
 * quiet icon, there where the app updates itself. The popover is one
 * line, a mark a machine and one button for them all (ADR 0218). This
 * machine's row holds this window's app: one Update takes both. Each
 * machine decides for itself; the widget only shows and asks.
 *
 *   in    what each machine's engine says on `updates.state`
 *         (`heard.tsx`), this machine's with its app's part (ADR 0137)
 *   draws its icon, one state over them all, and the popover
 *   runs  `updates.check` and `updates.restart` on a machine
 *
 * It always stands on the bar, last on the right where `[bar]` does not
 * place it (`../layout/placed.ts`).
 */
import type { Widget } from "@banda/ui/module"
import { UPDATE } from "../widget-ids"
import { Button } from "@banda/ui/components/button"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { Spinner } from "@banda/ui/components/spinner"
import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { useNow } from "@banda/ui/hooks/use-now"
import { kept } from "@banda/ui/lib/kept"
import { cn } from "@banda/ui/lib/utils"
import { MINUTE } from "@banda/ui/lib/words"
import {
  type ComponentProps,
  type ReactNode,
  type RefObject,
  useCallback,
  useEffect,
  useEffectEvent,
  useRef,
  useState,
} from "react"
import type { Engine } from "@banda/contract"
import type { AppUpdate, Moving } from "@banda/contract/updates"
import {
  ArrowUpIcon,
  CheckIcon,
  CircleAlertIcon,
  CircleCheckIcon,
  ClockIcon,
} from "lucide-react"
import { useWorkingHere } from "../../calls/stores"
import {
  FollowUpdates,
  useEngineFor,
  useKeptUpdates,
  useMachineUpdates,
} from "./heard"
import {
  type Head,
  headOf,
  hoverHead,
  hoverOf,
  knownOf,
  type Known,
  type Listed,
  type MachineUpdates,
  newestOf,
  plainOf,
  type Row,
  rowOf,
  shownOn,
  terminalsOf,
  turnsOf,
  updatingRow,
} from "./machines"
import { SHOW_AFTER, STOPS_AFTER, UPDATED_FOR } from "./updating"

/** How long the widget takes to grow into the bar or out of it. */
const LEAVES_IN = 240

/** How long a machine may update, since the Person said so, before its
 * row says it could not. */
const UPDATES_IN = 2 * MINUTE

/** What the Person's Update did on a machine, until its row says the
 * rest by itself: it could not (`trouble`, as the program said it), or
 * it updates to `to` since `busy`. */
type Acted =
  { trouble: string } | { busy: number; to?: string; stops?: boolean }

/** `row` as it stands at `now` since the Person acted on its machine.
 * An Update said of another version than the row's is over. */
function actedRow(row: Row, acted: Acted | undefined, now: number): Row {
  if (!acted) return row
  const failed = (trouble: string): Row => ({
    ...row,
    kind: "failed",
    status: "Couldn't update",
    why: plainOf(trouble),
    details: trouble,
    act: "retry",
  })
  if ("trouble" in acted) return failed(acted.trouble)
  const asked = row.kind === "ready" || (acted.stops && row.kind === "waits")
  if (!asked || row.to !== acted.to) return row
  if (now - acted.busy > UPDATES_IN) return failed("Updating took too long.")
  return updatingRow(row)
}

/** The rows, this machine's with its app in it, each as it stands since
 * the Person last acted on its machine; `turns` Agents work on this
 * machine. */
function useRows(
  machines: readonly MachineUpdates[],
  now: number,
  acted: ReadonlyMap<string, Acted>,
  turns?: number
) {
  const found = newestOf(undefined, machines)
  return machines.map((machine) => {
    const said = rowOf(
      machine,
      now,
      machine.host === undefined ? turns : undefined,
      found
    )
    return { machine, row: actedRow(said, acted.get(machine.host ?? ""), now) }
  })
}

/** The versions this app's windows showed it updated to: a window that
 * loads again, or another of its windows, says no more of it (ADR 0137,
 * decision 5). */
const seenUpdates = kept(
  "banda.update.seen",
  (value): value is true => value === true,
  8
)

/** This machine, as the widget shows it: once this app's windows showed
 * that Banda updated (`seen`), its app says nothing more of it. */
function shownHere(machine: MachineUpdates, seen: boolean): MachineUpdates {
  const app = machine.said?.app
  if (machine.host !== undefined || !seen || app?.phase !== "updated")
    return machine
  return {
    ...machine,
    said: { ...machine.said!, app: { ...app, phase: "none" } },
  }
}

/** The widget, on this machine's `engine`. */
export function UpdateWidget({ engine }: { engine: Engine }) {
  const heard = useMachineUpdates()
  // This machine is the first.
  const running = heard[0]?.said?.app?.running
  const seen = seenUpdates.use()[running ?? ""] === true
  const setSeen = useCallback(() => {
    if (running !== undefined) seenUpdates.put(running, true)
  }, [running])
  const here = heard[0] && shownHere(heard[0], seen)
  const machines = here && here !== heard[0] ? [here, ...heard.slice(1)] : heard
  const app = here?.said?.app
  // While an Update drains, the minutes it says left keep up.
  const drains = machines.some(
    ({ said }) => said?.held && said.waits?.drains_until
  )
  const now = useNow(drains ? MINUTE / 6 : MINUTE)
  const [acted, setActed] = useState<ReadonlyMap<string, Acted>>(new Map())
  const rows = useRows(machines, now, acted, useWorkingHere())
  const act = useCallback(
    (host: string | undefined, next?: Acted) =>
      setActed((was) => {
        if (next === undefined && !was.has(host ?? "")) return was
        const now = new Map(was)
        if (next === undefined) now.delete(host ?? "")
        else now.set(host ?? "", next)
        return now
      }),
    []
  )
  // The look the Person asked for runs.
  const [checking, setChecking] = useState(false)
  const engineFor = useEngineFor(engine)
  const check = (machine: MachineUpdates) =>
    engineFor(machine.host)
      .call("updates.check", {})
      .catch(() => {})
  // Nothing looks while a machine installs or restarts.
  const busy = rows.some(({ row }) => row.kind === "updating")
  // Each machine's engine looks, and this machine's app reads what its
  // engine found; the bar turns while they do, and none looks twice.
  const checkAll = () => {
    if (checking || busy) return
    setChecking(true)
    void Promise.all(
      rows
        .filter(({ machine }) => !machine.away)
        .map(({ machine }) => check(machine))
    ).finally(() => setChecking(false))
  }
  const asked = useEffectEvent(checkAll)
  const [open, setOpen] = useState(false)
  const { opened } = useKeptUpdates()
  // The machine the sidebar opened it at.
  const [lit, setLit] = useState<string>()
  const head = headOf(rows, app, now, checking, lit)
  useEffect(
    () =>
      opened.subscribe(() => {
        const { host, check } = opened.get()
        setLit(host)
        setOpen(true)
        if (check) asked()
      }),
    [opened]
  )
  const shown = shownOn(head, app) || open
  // What it last showed, while it shrinks out of the bar.
  const [last, setLast] = useState<Head>()
  if (shown && !sameHead(head, last)) setLast(head)
  useEffect(() => {
    if (shown) return
    const timer = setTimeout(() => setLast(undefined), LEAVES_IN)
    return () => clearTimeout(timer)
  }, [shown])
  useUpdatedFor(app, open, setSeen)
  const drawn = shown ? head : last
  const { update, stop } = useUpdateThere(engineFor, (machine, next) =>
    act(machine.host, next)
  )
  const acts = {
    update: () => head.on.forEach(({ machine, row }) => update(machine, row)),
    stop: () => head.on.forEach(({ machine, row }) => stop(machine, row)),
    retry: () =>
      head.on.forEach(({ machine }) => {
        act(machine.host)
        void check(machine)
      }),
    check: checkAll,
  }
  // The keys start on the one button as the popover opens.
  const button = useRef<HTMLButtonElement>(null)
  const follow = <FollowUpdates engine={engine} />
  if (!drawn) return follow
  const line = hoverHead(drawn)
  const quiet = drawn.look === "quiet" || drawn.look === "ok"
  const widget = (
    <span data-update-slot={shown ? "in" : "out"} className="flex">
      <Popover
        open={open && shown}
        onOpenChange={(next) => {
          setOpen(next)
          if (!next) {
            setLit(undefined)
            // That Banda updated was seen.
            if (app?.phase === "updated") setSeen()
          }
        }}
      >
        <PopoverTrigger
          render={
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={line}
              title={line}
              data-update={quiet ? "quiet" : drawn.look}
              className={cn(
                "text-muted-foreground hover:text-foreground",
                quiet && "opacity-55 hover:opacity-100",
                drawn.look === "failed" &&
                  "text-destructive hover:text-destructive",
                // The check is drawn in the colour of what was added.
                drawn.look === "updated" && "[&_svg]:text-added"
              )}
            />
          }
        >
          <UpdateIcon head={drawn} dot />
        </PopoverTrigger>
        <PopoverContent initialFocus={() => button.current ?? true}>
          <About
            head={head}
            rows={rows}
            known={knownOf(app, machines, now)}
            lit={lit}
            acts={acts}
            button={button}
          />
        </PopoverContent>
      </Popover>
    </span>
  )
  return (
    <>
      {follow}
      {/* A download over in two seconds never shows. */}
      {drawn.look === "downloading" && !app?.always && !open ? (
        <After ms={SHOW_AFTER}>{widget}</After>
      ) : (
        widget
      )}
    </>
  )
}

const sameHead = (a: Head, b: Head | undefined) =>
  b !== undefined && JSON.stringify(a) === JSON.stringify(b)

/** The popover: what is so over every machine, a mark a machine where
 * there are several, and the one button. */
function About({
  head,
  rows,
  known,
  lit,
  acts,
  button,
}: {
  head: Head
  rows: readonly Listed[]
  known: Known
  lit?: string
  acts: Record<"update" | "stop" | "retry" | "check", () => void>
  /** The one button, where the keys start. */
  button: RefObject<HTMLButtonElement | null>
}) {
  return (
    <>
      <div className="flex items-center gap-3">
        <Glyph head={head} />
        <div className="min-w-0">
          <PopoverTitle data-update-title>{head.title}</PopoverTitle>
          {head.say && (
            <div
              className="text-meta text-muted-foreground tabular-nums"
              title={head.details}
              data-update-say
            >
              {head.say}
            </div>
          )}
        </div>
      </div>
      {head.command && (
        <code className="truncate rounded-control bg-muted px-2 py-1.5 text-meta">
          {head.command}
        </code>
      )}
      {rows.length > 1 && (
        <div>
          {rows.map(({ machine, row }) => (
            <MachineRow
              key={machine.host ?? ""}
              machine={machine}
              row={row}
              hover={hoverOf(row, known)}
              lit={lit !== undefined && machine.host === lit}
            />
          ))}
        </div>
      )}
      <Foot head={head} acts={acts} button={button} />
    </>
  )
}

/** The head's sign: the bar's icon, larger, on its state's colour. */
function Glyph({ head }: { head: Head }) {
  const { look } = head
  const good = look === "ok" || look === "updated" || look === "ready"
  return (
    <span
      className={cn(
        "grid size-9 shrink-0 place-items-center rounded-control",
        good
          ? "bg-added/12 text-added"
          : look === "failed"
            ? "bg-destructive/12 text-destructive"
            : "bg-foreground/6"
      )}
    >
      {look === "ok" || look === "updated" ? (
        <CircleCheckIcon className="size-5" />
      ) : look === "failed" ? (
        <CircleAlertIcon className="size-5" />
      ) : (
        <UpdateIcon head={head} className="size-5" />
      )}
    </span>
  )
}

/** The popover's one button, or how far it is where there is nothing to
 * ask: always the same height, so nothing jumps. */
function Foot({
  head,
  acts,
  button,
}: {
  head: Head
  acts: Record<"update" | "stop" | "retry" | "check", () => void>
  button: RefObject<HTMLButtonElement | null>
}) {
  const { act, command } = head
  const [copied, copy] = useCopied()
  if (head.look === "downloading" || head.look === "updating")
    return (
      <div className="flex h-8 items-center">
        <div
          role="progressbar"
          aria-label={head.title}
          aria-valuenow={
            head.share === undefined ? undefined : Math.round(head.share * 100)
          }
          data-update-meter={head.share === undefined ? "" : undefined}
          className="h-1 w-full overflow-hidden rounded-full bg-foreground/10"
        >
          <div
            className={cn(
              "h-full rounded-full transition-transform duration-500",
              // How far is not known: a quiet track the light runs over.
              head.share === undefined ? "bg-foreground/25" : "bg-foreground/70"
            )}
            style={{
              transform: `translateX(${((head.share ?? 1) - 1) * 100}%)`,
            }}
          />
        </div>
      </div>
    )
  if (act === "stop")
    return (
      <StopButton
        ref={button}
        rows={head.on}
        variant="secondary"
        className="w-full"
        onStop={acts.stop}
      />
    )
  return (
    <Button
      ref={button}
      variant={act === "update" || act === "copy" ? "default" : "secondary"}
      className="w-full"
      disabled={act === undefined}
      onClick={() => {
        if (act === "copy") copy(command ?? "")
        else if (act) acts[act]()
      }}
    >
      {act === "update"
        ? "Update"
        : act === "retry"
          ? "Try again"
          : act === "copy"
            ? copied
              ? "Copied"
              : "Copy command"
            : act === "check"
              ? "Check now"
              : "Checking…"}
    </Button>
  )
}

/** Stops the Agents `rows` wait for, and updates. It comes where Update
 * was, so it takes no click at first: the second of a double one stops
 * no Agent. */
export function StopButton({
  rows,
  onStop,
  ...button
}: {
  rows: readonly { row: Row }[]
  onStop: () => void
} & Pick<
  ComponentProps<typeof Button>,
  "ref" | "variant" | "size" | "className"
>) {
  const came = useRef(Infinity)
  useEffect(() => {
    came.current = performance.now()
  }, [])
  const one = turnsOf(rows) === 1
  const open = terminalsOf(rows)
  const closes =
    open > 0
      ? `Closes ${open === 1 ? "a terminal" : `${open} terminals`} too. `
      : ""
  return (
    <Button
      {...button}
      title={`${closes}Banda goes on with ${one ? "its turn" : "their turns"} once it updated`}
      onClick={() => {
        if (performance.now() - came.current > STOPS_AFTER) onStop()
      }}
    >
      Stop {one ? "it" : "them"} and update
    </Button>
  )
}

/** A machine's row: its name and one mark, whose hover says why. */
function MachineRow({
  machine,
  row,
  hover,
  lit,
}: {
  machine: MachineUpdates
  row: Row
  /** The versions it runs and goes to, each with its day. */
  hover?: string
  lit: boolean
}) {
  return (
    <div
      data-machine={machine.host ?? "here"}
      data-row={row.kind}
      className={cn(
        "flex h-7.5 items-center gap-2.5 rounded-control px-2",
        row.kind === "away" && "opacity-55",
        lit && "bg-accent/60"
      )}
    >
      <span className="text-muted-foreground">
        <MachineIcon icon={machine.icon} size={14} />
      </span>
      <span className="min-w-0 flex-1 truncate" title={hover}>
        {machine.name}
      </span>
      <RowMark row={row} />
    </div>
  )
}

/** What stands at a row's right: a sign where one says it all, else its
 * word. One ready has none: the button is for it. */
function RowMark({ row }: { row: Row }) {
  if (row.kind === "ready" || !row.status) return null
  const sign =
    row.kind === "ok" ? (
      <CheckIcon className="size-4 text-added" />
    ) : row.kind === "updating" || row.kind === "taking" ? (
      <Spinner aria-hidden className="size-3.5" />
    ) : row.kind === "failed" ? (
      <CircleAlertIcon className="size-4 text-destructive" />
    ) : null
  return (
    <span
      className="inline-flex shrink-0 items-center gap-1.5 text-meta text-muted-foreground tabular-nums"
      title={
        [sign && row.status, row.why].filter(Boolean).join(". ") || undefined
      }
    >
      {sign}
      <span className={cn(sign && "sr-only")}>{row.status}</span>
      {row.kind === "waits" && <ClockIcon className="size-3.5" />}
    </span>
  )
}

/**
 * Update on a machine (ADR 0137, decision 3; ADR 0218): one call,
 * `updates.restart`, which moves the engine and asks the app there to
 * restart. `update` stops no Agent: where some work, the engine holds it
 * until they are done. `stop` stops them, and Banda goes on with their
 * turns once. A row says it from the click (`busy`), until the machine
 * says the rest itself; what fails is said on it (`trouble`).
 */
export function useUpdateThere(
  engineFor: (host: string | undefined) => Engine,
  tell: (machine: MachineUpdates, acted?: Acted) => void
) {
  const go = (
    machine: MachineUpdates,
    row: Row,
    how: { force?: boolean; wait?: boolean }
  ) => {
    tell(machine, { busy: Date.now(), to: row.to, stops: how.force })
    void engineFor(machine.host)
      .call("updates.restart", how)
      .then(
        (moving: Moving) => {
          // Held, its machine says so; there already, nothing comes; else
          // its row says each step.
          if (moving.held || moving.from === moving.to) tell(machine)
        },
        (error: Error) => tell(machine, { trouble: error.message })
      )
  }
  return {
    update: (machine: MachineUpdates, row: Row) =>
      go(machine, row, { wait: true }),
    stop: (machine: MachineUpdates, row: Row) =>
      go(machine, row, { force: true }),
  }
}

/** Says that Banda updated `UPDATED_FOR`, unless the Person opened the
 * popover: then until they close it (ADR 0072, decision 4). `seen` then. */
function useUpdatedFor(
  app: AppUpdate | undefined,
  open: boolean,
  seen: () => void
) {
  const updated = app?.phase === "updated"
  useEffect(() => {
    if (!updated || open) return
    // Only while the window has the focus: a Mac's Banda that updated
    // unseen opens with no window (ADR 0121), and says so once the Person
    // comes to it. A window opened hidden is not, to its page, hidden.
    let timer: ReturnType<typeof setTimeout> | undefined
    const follow = () => {
      clearTimeout(timer)
      timer = document.hasFocus() ? setTimeout(seen, UPDATED_FOR) : undefined
    }
    follow()
    addEventListener("focus", follow)
    addEventListener("blur", follow)
    return () => {
      clearTimeout(timer)
      removeEventListener("focus", follow)
      removeEventListener("blur", follow)
    }
  }, [updated, open, seen])
}

/** Copies a text, and says so a moment. */
function useCopied(): [boolean, (text: string) => void] {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const timer = setTimeout(() => setCopied(false), 1500)
    return () => clearTimeout(timer)
  }, [copied])
  return [
    copied,
    (text) =>
      void navigator.clipboard.writeText(text).then(() => setCopied(true)),
  ]
}

/** The arrow up in a circle (ADR 0072, decision 2): drawn to the share
 * that is down, a green dot once a version is ready,
 * a short arc running round while Banda looks, a `!` when it failed, a
 * clock while the Person's Update drains for the Agents, and a check
 * once Banda updated. globals.css moves it by
 * `data-update-icon`. */
function UpdateIcon({
  head,
  dot = false,
  className = "size-4",
}: {
  head: Head
  /** Whether what waits for the Person has its dot: on the bar. */
  dot?: boolean
  className?: string
}) {
  const { look } = head
  // A version ready, or what waits for the Person's word.
  const mark = dot && (look === "ready" || head.asks) && (
    <span
      data-update-dot
      className="absolute -top-0.5 -right-0.5 size-1.5 rounded-full bg-added ring-2 ring-background"
    />
  )
  if (look === "waits")
    return (
      <span className="relative inline-grid place-items-center">
        <ClockIcon
          data-update-icon="waits"
          className={cn("shrink-0", className)}
        />
        {mark}
      </span>
    )
  const around = 2 * Math.PI * 9.5
  const turns = look === "looking" || look === "updating"
  const share = turns ? 0.22 : (head.share ?? 1)
  // What installs turns as what looks does.
  const state = turns ? "looking" : look === "ok" ? "quiet" : look
  return (
    <span className="relative inline-grid place-items-center">
      <svg
        viewBox="0 0 24 24"
        aria-hidden="true"
        data-update-icon={state}
        className={cn("shrink-0 overflow-visible", className)}
        fill="none"
        stroke="currentColor"
        strokeWidth="1.9"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <circle data-track cx="12" cy="12" r="9.5" />
        <circle
          data-ring
          cx="12"
          cy="12"
          r="9.5"
          strokeDasharray={around}
          strokeDashoffset={around * (1 - share)}
        />
        <path data-arrow d="M12 16.2V8.3M8.6 11.6 12 8.2l3.4 3.4" />
        <path data-check d="m8.4 12.3 2.5 2.5 4.8-5" />
        <path data-bang d="M12 7.6v5.2M12 16.3v.1" />
      </svg>
      {mark}
    </span>
  )
}

/** Draws `children` only once it has been there `ms` milliseconds. */
function After({ ms, children }: { ms: number; children: ReactNode }) {
  const [shown, setShown] = useState(false)
  useEffect(() => {
    const timer = setTimeout(() => setShown(true), ms)
    return () => clearTimeout(timer)
  }, [ms])
  return shown ? children : null
}

export const updateWidget: Widget = {
  id: UPDATE,
  name: "Update",
  icon: ArrowUpIcon,
  when: "shows only while there is one",
  about:
    "Banda's updates, of this window and of each machine: what is ready, and a restart into it.",
  Widget: ({ engine }) => <UpdateWidget engine={engine} />,
}
