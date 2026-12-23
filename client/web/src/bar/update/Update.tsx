/**
 * The updates widget on the bar's right (ADR 0131, decision 1; ADR 0119;
 * ADR 0072): one widget over this window's app and every machine the
 * window shows. The bar has its icon alone, the worst state over them
 * all: red when something failed, a dot when something is ready, the
 * ring while it downloads, else a quiet icon, there only for Banda Dev
 * (ADR 0045). The popover is mock v2's variant A: a title in one line, a
 * row a machine with one word at its right and at most one button, and
 * when they last checked. This machine's row holds this window's app: one
 * Update takes both. Each machine decides for itself; the widget only
 * shows and asks.
 *
 *   in    what each machine's engine says on `updates.state`
 *         (`heard.tsx`), this machine's with its app's part (ADR 0137)
 *   draws its icon, the worst state over them all, and the popover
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
  PopoverHeader,
  PopoverTitle,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@banda/ui/components/collapsible"
import { works } from "@banda/ui/components/banda-mark"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import { useNow } from "@banda/ui/hooks/use-now"
import { kept } from "@banda/ui/lib/kept"
import { MENU_SEPARATOR } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import { MINUTE } from "@banda/ui/lib/words"
import {
  type ReactNode,
  type RefObject,
  useCallback,
  useContext,
  useEffect,
  useEffectEvent,
  useRef,
  useState,
} from "react"
import type { Engine } from "@banda/contract"
import type { AppUpdate, Moving } from "@banda/contract/updates"
import { sameEach, useStore } from "@banda/core/react"
import {
  ArrowUpIcon,
  CheckIcon,
  ChevronRightIcon,
  ClockIcon,
} from "lucide-react"
import {
  HERE,
  StoresContext,
  useWorkingHere,
  workingHere,
} from "../../calls/stores"
import {
  FollowUpdates,
  useEngineFor,
  useKeptUpdates,
  useMachineUpdates,
} from "./heard"
import {
  hoverOf,
  knownOf,
  lookedOf,
  lookedWords,
  type MachineUpdates,
  nameOf,
  newestOf,
  plainOf,
  type Row,
  rowOf,
  shownOn,
  titleOf,
  updatingRow,
  upToDate,
  type Worst,
  worstOf,
} from "./machines"
import { SHOW_AFTER, UPDATED_FOR } from "./updating"

/** How long the widget takes to grow into the bar or out of it. */
const LEAVES_IN = 240

/** How long a machine may update, since the Person said so, before its
 * row says it could not. */
const UPDATES_IN = 2 * MINUTE

/** What the Person's Update did on a machine, until its row says the
 * rest by itself: it could not (`trouble`, as the program said it), or
 * it updates to `to` since `busy`. */
type Acted = { trouble: string } | { busy: number; to?: string }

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
  if (row.kind !== "ready" || row.to !== acted.to) return row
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
  // This machine is the first, and its app is in what it says.
  const found = newestOf(machines[0]?.said?.app, machines)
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
  const worst = worstOf(app, rows, checking)
  const [open, setOpen] = useState(false)
  const { opened } = useKeptUpdates()
  // The machine the sidebar opened it at.
  const [lit, setLit] = useState<string>()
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
  const shown = shownOn(worst, app) || open
  // What it last showed, while it shrinks out of the bar.
  const [last, setLast] = useState<Worst>()
  if (shown && !sameWorst(worst, last)) setLast(worst)
  useEffect(() => {
    if (shown) return
    const timer = setTimeout(() => setLast(undefined), LEAVES_IN)
    return () => clearTimeout(timer)
  }, [shown])
  useUpdatedFor(app, open, setSeen)
  const drawn = shown ? worst : last
  // The popover's rows and foot: the keys start there as it opens, on a
  // row's button or Check now, never on a link of its head.
  const acts = useRef<HTMLDivElement>(null)
  const follow = <FollowUpdates engine={engine} />
  if (!drawn) return follow
  const line = barWords(drawn, nameOf(app))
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
              data-update={drawn.kind}
              className={cn(
                "text-muted-foreground hover:text-foreground",
                drawn.kind === "quiet" && "opacity-55 hover:opacity-100",
                drawn.kind === "failed" &&
                  "text-destructive hover:text-destructive",
                // The check is drawn in the colour of what was added.
                drawn.kind === "updated" && "[&_svg]:text-added"
              )}
            />
          }
        >
          <UpdateIcon worst={drawn} />
        </PopoverTrigger>
        <PopoverContent
          variant="menu"
          initialFocus={() => acts.current?.querySelector("button") ?? true}
        >
          <About
            acts={acts}
            app={app}
            machines={machines}
            rows={rows}
            engineFor={engineFor}
            lit={lit}
            now={now}
            act={act}
            check={check}
            checkAll={checkAll}
            busy={busy}
          />
        </PopoverContent>
      </Popover>
    </span>
  )
  return (
    <>
      {follow}
      {/* A download over in two seconds never shows. */}
      {drawn.kind === "downloading" && !app?.always && !open ? (
        <After ms={SHOW_AFTER}>{widget}</After>
      ) : (
        widget
      )}
    </>
  )
}

const sameWorst = (a: Worst, b: Worst | undefined) =>
  b !== undefined && JSON.stringify(a) === JSON.stringify(b)

/** The line on hover, which says what the bar's icon shows, of the Banda
 * named `name`. */
export function barWords(worst: Worst, name: string): string {
  switch (worst.kind) {
    case "failed":
      return `Couldn't update ${worst.name}`
    case "updated":
      return `Updated to ${worst.version}`
    case "ready":
      return worst.version
        ? `${name} ${worst.version} is ready`
        : "An update is ready"
    case "downloading":
      return `Downloading${worst.version ? ` ${worst.version}` : ""} · ${Math.round(worst.share * 100)}%`
    case "updating":
      return `Updating${worst.version ? ` to ${worst.version}` : ""}`
    case "waits":
      return worst.restarting
    case "looking":
      return "Checking for updates…"
    case "quiet":
      return worst.title ?? upToDate(name)
  }
}

/** The popover: its title, a row a machine, and when they checked. */
function About({
  acts,
  app,
  machines,
  rows,
  engineFor,
  lit,
  now,
  act,
  check,
  checkAll,
  busy,
}: {
  /** Its rows and foot, where the keys start. */
  acts: RefObject<HTMLDivElement | null>
  app: AppUpdate | undefined
  machines: readonly MachineUpdates[]
  rows: readonly { machine: MachineUpdates; row: Row }[]
  engineFor: (host: string | undefined) => Engine
  lit?: string
  now: number
  act: (host: string | undefined, next?: Acted) => void
  check: (machine: MachineUpdates) => Promise<unknown>
  checkAll: () => void
  busy: boolean
}) {
  const known = knownOf(app, machines, now)
  const { title, say, prs } = titleOf(rows, newestOf(app, machines), known)
  const updating = useUpdateThere(engineFor, (machine, next) =>
    act(machine.host, next)
  )
  const retry = (machine: MachineUpdates) => {
    act(machine.host)
    void check(machine)
  }
  return (
    <>
      <PopoverHeader>
        <PopoverTitle data-update-title>{title}</PopoverTitle>
        {(say || prs) && (
          <div
            className="text-meta text-muted-foreground tabular-nums"
            data-update-say
          >
            {say}
            {say && prs && " · "}
            {prs && <Prs prs={prs} />}
          </div>
        )}
      </PopoverHeader>
      <div ref={acts}>
        <div className="mt-1">
          {rows.map(({ machine, row }) => (
            <MachineRow
              key={machine.host ?? ""}
              machine={machine}
              row={row}
              hover={hoverOf(row, known)}
              lit={lit !== undefined && machine.host === lit}
              onUpdate={() => updating.ask(machine, row)}
              onRestart={() => updating.restartNow(machine, row)}
              onRetry={() => retry(machine)}
            />
          ))}
        </div>
        <div role="separator" className={MENU_SEPARATOR} />
        <div className="flex items-center pl-2">
          <span className="text-meta text-muted-foreground">
            {lookedWords(lookedOf(machines), now)}
          </span>
          <Button
            variant="ghost"
            size="sm"
            className="ml-auto"
            disabled={busy}
            onClick={checkAll}
          >
            Check now
          </Button>
        </div>
      </div>
      {updating.dialog}
    </>
  )
}

/** Where a PR of Banda's is read. */
const PULL = "https://github.com/0x1oceanlabs/banda/pull/"

/** How many PRs the head names before it counts the rest. */
const PRS_NAMED = 2

/** The PRs a version holds, each a link to it: the first two, and how
 * many more. */
function Prs({ prs }: { prs: readonly number[] }) {
  const more = prs.length - PRS_NAMED
  return (
    <>
      {prs.slice(0, PRS_NAMED).map((pr, at) => (
        <span key={pr}>
          {at > 0 && ", "}
          <a
            href={`${PULL}${pr}`}
            target="_blank"
            rel="noreferrer"
            className="hover:text-foreground hover:underline"
          >
            #{pr}
          </a>
        </span>
      ))}
      {more > 0 && ` +${more}`}
    </>
  )
}

/** A machine's row: its name, one word or one button, and a why. */
function MachineRow({
  machine,
  row,
  hover,
  lit,
  onUpdate,
  onRestart,
  onRetry,
}: {
  machine: MachineUpdates
  row: Row
  /** The versions it runs and goes to, each with its day. */
  hover?: string
  lit: boolean
  onUpdate: () => void
  onRestart: () => void
  onRetry: () => void
}) {
  return (
    <div
      data-machine={machine.host ?? "here"}
      data-row={row.kind}
      className={cn(
        "grid min-h-7.5 grid-cols-[--spacing(4)_minmax(0,1fr)_auto] items-center gap-x-2 gap-y-0.5 rounded-control py-1 pr-1 pl-2",
        row.kind === "away" && "opacity-55",
        lit && "bg-accent/60"
      )}
    >
      <span className="grid place-items-center text-muted-foreground">
        <MachineIcon icon={machine.icon} size={14} />
      </span>
      <span className="min-w-0 truncate font-medium" title={hover}>
        {machine.name}
        {machine.host === undefined && (
          <span className="ms-1 text-meta font-normal text-muted-foreground">
            this machine
          </span>
        )}
      </span>
      <Corner row={row} onUpdate={onUpdate} onRetry={onRetry} />
      {row.kind === "taking" && (
        <span className="col-span-2 col-start-2 my-0.5 h-0.75 overflow-hidden rounded-full bg-foreground/10">
          <i
            role="progressbar"
            aria-valuenow={Math.round((row.share ?? 0) * 100)}
            className="block h-full bg-foreground opacity-70 transition-[width] duration-500"
            style={{ width: `${(row.share ?? 0) * 100}%` }}
          />
        </span>
      )}
      {row.why && (
        <span className="col-span-2 col-start-2 text-meta leading-snug text-muted-foreground">
          {row.why}
        </span>
      )}
      {row.act === "restart" && (
        <span className="col-span-2 col-start-2 mt-0.5">
          <Button
            variant="outline"
            size="xs"
            className="text-destructive hover:text-destructive"
            onClick={onRestart}
          >
            Restart now
          </Button>
        </span>
      )}
      {row.command && (
        <span className="col-span-2 col-start-2 mt-0.5 flex items-center gap-1.5 rounded-control bg-muted py-1 pr-1 pl-2">
          <code className="min-w-0 flex-1 truncate text-meta text-foreground">
            {row.command}
          </code>
          <Copy text={row.command} />
        </span>
      )}
      {row.details && <Details text={row.details} />}
    </div>
  )
}

/** What stands at a row's right: its one button, or its one word. */
function Corner({
  row,
  onUpdate,
  onRetry,
}: {
  row: Row
  onUpdate: () => void
  onRetry: () => void
}) {
  if (row.act === "update")
    return (
      <Button size="sm" onClick={onUpdate}>
        Update
      </Button>
    )
  if (row.act === "retry")
    return (
      <Button variant="outline" size="sm" onClick={onRetry}>
        Try again
      </Button>
    )
  if (!row.status) return <span />
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 text-meta whitespace-nowrap text-muted-foreground tabular-nums",
        row.kind === "updating" && "text-foreground"
      )}
    >
      {row.kind === "updating" && <Spinner aria-hidden className="size-3" />}
      {row.kind === "ok" && <CheckIcon className="size-3.5 text-added" />}
      {row.kind === "waits" &&
        (row.status.startsWith("After") || row.act === "restart") && (
          <ClockIcon className="size-3.25" />
        )}
      {row.status}
    </span>
  )
}

/** What went wrong, as the program said it: folded under Details. */
function Details({ text }: { text: string }) {
  return (
    <Collapsible className="col-span-2 col-start-2 text-small text-muted-foreground">
      <CollapsibleTrigger className="group inline-flex items-center gap-0.5 hover:text-foreground">
        <ChevronRightIcon className="size-3 transition-transform group-data-[panel-open]:rotate-90" />
        Details
      </CollapsibleTrigger>
      <CollapsibleContent>
        <pre className="mt-1 mb-0.5 rounded-small bg-foreground/6 px-2 py-1.5 font-mono text-small whitespace-pre-wrap select-text">
          {text}
        </pre>
      </CollapsibleContent>
    </Collapsible>
  )
}

/**
 * Update on a machine (ADR 0137, decision 3): one call, `updates.restart`,
 * which moves the engine and asks the app there to restart. Its row says
 * so from the click (`busy`), until the machine says the rest itself.
 * While Agents work there whom that would stop, it asks once, and waiting
 * is the default: the engine holds the Update until they are done. What
 * fails is said on the row (`trouble`). `ask` updates a machine's row;
 * `dialog` is drawn where it asks.
 */
export function useUpdateThere(
  engineFor: (host: string | undefined) => Engine,
  tell: (machine: MachineUpdates, acted?: Acted) => void
) {
  const [asking, setAsking] = useState<{
    machine: MachineUpdates
    row: Row
    turns: number
    stops: boolean
  }>()
  const close = useCallback(() => setAsking(undefined), [])
  const stores = useContext(StoresContext)
  const go = (
    machine: MachineUpdates,
    row: Row,
    how: { force?: boolean; wait?: boolean }
  ) => {
    tell(machine, { busy: Date.now(), to: row.to })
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
  const ask = (machine: MachineUpdates, row: Row) => {
    tell(machine)
    // The app's restart stops the Agents where the engine stops with it.
    const stops = row.app === true && machine.said?.with_app === true
    const turns = stops
      ? workingHere(stores)
      : row.engine
        ? (machine.said?.waits?.turns ?? 0)
        : 0
    if (turns > 0) setAsking({ machine, row, turns, stops })
    else go(machine, row, {})
  }
  const now = () => {
    if (!asking) return
    close()
    go(asking.machine, asking.row, { force: true })
  }
  const later = () => {
    if (!asking) return
    close()
    go(asking.machine, asking.row, { wait: true })
  }
  return {
    ask,
    /** Restart now, while the engine drains for the Agents: it stops
     * them, and Banda goes on with their turns once. */
    restartNow: (machine: MachineUpdates, row: Row) =>
      go(machine, row, { force: true }),
    dialog: (
      <UpdateDialog
        machine={asking?.machine}
        turns={asking?.turns ?? 0}
        stops={asking?.stops ?? false}
        onNow={now}
        onLater={later}
        onClose={close}
      />
    ),
  }
}

/** While Agents work there: wait for them, or stop them and update. */
function UpdateDialog({
  machine,
  turns,
  stops,
  onNow,
  onLater,
  onClose,
}: {
  machine: MachineUpdates | undefined
  /** The Agents that work there, which updating now stops. */
  turns: number
  /** The app's restart is what stops them: the engine's own `updates`
   * setting says nothing of it. */
  stops: boolean
  onNow: () => void
  onLater: () => void
  onClose: () => void
}) {
  const working = useWorkingOn(machine?.host)
  const name = machine?.name ?? ""
  // One set to ask takes nothing by itself: waiting is only a Cancel.
  const asks =
    !stops &&
    (machine?.said?.takes === "ask" || machine?.said?.waits?.person === true)
  const agents = turns === 1 ? "An Agent is" : `${turns} Agents are`
  return (
    <Dialog
      open={machine !== undefined}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      <DialogContent showCloseButton={false}>
        <DialogHeader>
          <DialogTitle>
            {agents} working on {name}
          </DialogTitle>
          <DialogDescription>
            Updating now stops {turns === 1 ? "it" : "them"}.
            {!asks && " Or Banda updates by itself as soon as they finish."}
          </DialogDescription>
        </DialogHeader>
        {working.length > 0 && (
          <ul className="list-disc ps-5 text-ui leading-relaxed text-muted-foreground">
            {working.map((title, i) => (
              <li key={`${i}-${title}`}>{title}</li>
            ))}
          </ul>
        )}
        <DialogFooter>
          <Button
            type="button"
            variant="ghost"
            className="text-destructive hover:text-destructive"
            onClick={onNow}
          >
            Stop {turns === 1 ? "it" : "them"} and update
          </Button>
          <Button type="button" autoFocus onClick={asks ? onClose : onLater}>
            {asks ? "Cancel" : "Update when they finish"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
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

/** The titles of the Threads at work on host `host`, this machine's
 * where none, as its Watches list them. */
function useWorkingOn(host: string | undefined): string[] {
  const stores = useContext(StoresContext)
  const select = useCallback(
    () =>
      Object.values(stores.hosts.get(host ?? HERE) ?? {})
        .flat()
        .filter((listed) => works(listed.mark))
        .map((listed) => listed.title),
    [stores, host]
  )
  return useStore(stores.items, select, sameEach)
}

/** Copies `text`, and says so a moment. */
function Copy({ text }: { text: string }) {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const timer = setTimeout(() => setCopied(false), 1500)
    return () => clearTimeout(timer)
  }, [copied])
  return (
    <Button
      size="sm"
      variant="ghost"
      onClick={() =>
        void navigator.clipboard.writeText(text).then(() => setCopied(true))
      }
    >
      {copied ? "Copied" : "Copy"}
    </Button>
  )
}

/** The arrow up in a circle (ADR 0072, decision 2): drawn to the share
 * that is down, a green dot once a version is ready,
 * a short arc running round while Banda looks, a `!` when it failed, a
 * clock while the Person's Update drains for the Agents, and a check
 * once Banda updated. globals.css moves it by
 * `data-update-icon`. */
function UpdateIcon({ worst }: { worst: Worst }) {
  // New turns wait for the restart: the clock, as the row says Waits.
  if (worst.kind === "waits")
    return <ClockIcon data-update-icon="waits" className="size-4 shrink-0" />
  const around = 2 * Math.PI * 9.5
  const share =
    worst.kind === "downloading"
      ? worst.share
      : worst.kind === "looking" || worst.kind === "updating"
        ? 0.22
        : 1
  // What installs turns as what looks does.
  const state = worst.kind === "updating" ? "looking" : worst.kind
  const dot = worst.kind === "ready"
  return (
    <span className="relative inline-grid place-items-center">
      <svg
        viewBox="0 0 24 24"
        aria-hidden="true"
        data-update-icon={state}
        className="size-4 shrink-0 overflow-visible"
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
      {dot && (
        <span
          data-update-dot
          className="absolute -top-0.5 -right-0.5 size-1.5 rounded-full bg-added ring-2 ring-background"
        />
      )}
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
