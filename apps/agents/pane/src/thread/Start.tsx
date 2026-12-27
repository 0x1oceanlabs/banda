/**
 * A Thread not yet started (ADR 0114, decisions 1 to 3): one phrase,
 * "Write to [who] in [where]", in the middle; a line under it when the
 * account it starts on needs saying; one quiet line, where it works and
 * whether it asks; what the Window offers in its place,
 * where it is a new tile's screen (ADR 0143, decision 2); then the
 * Project's latest Threads.
 * The Message box stays at the foot. A new Arc's is the same page, asked
 * as an Arc (#2742, row 73): "New Arc that hears [where]", and under it
 * how it will be named. While no Harness on the machine is
 * ready, the phrase gives way to "Connect an Agent" (ADR 0140, decision
 * 6).
 */
import { useMemo, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { ListedThread } from "@banda/contract/agents"
import { ArcOrb } from "@banda/ui/components/banda-mark"
import { Emblem } from "@banda/ui/components/emblem"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { Button } from "@banda/ui/components/button"
import { useLive } from "@banda/ui/hooks/use-live"
import { useNow } from "@banda/ui/hooks/use-now"
import type { PaneState } from "@banda/ui/pane"
import { useSlot } from "@banda/ui/slots"
import { ChevronDownIcon, MessageSquareIcon } from "lucide-react"
import { ago } from "@banda/ui/lib/words"
import { NewThreadBar } from "../composer/NewThread"
import { WhoMenu } from "../composer/WhoPicker"
import type { WhoGroup } from "../composer/who"
import { PHRASE_WORD } from "../settings/ThreadSettings"
import type { HarnessView } from "@banda/contract/harnesses"
import { FIRST_ARC, type NewArc } from "./new-arc"
import { threadsSource } from "../list/list"
import { threadPaneOf } from "../list/rows"

/** How many of the Project's Threads the start shows. */
const RECENT = 3

/** What a Person may ask of their first Arc (#5597). */
const TRIES = [
  "Lead the launch of my site",
  "Tell me every morning what waits for me",
  "Watch my pull requests and tell me what matters",
] as const

/** The phrase's line: what starts, and the words that pick. */
const PHRASE =
  "flex flex-wrap items-center justify-center gap-x-1 gap-y-0.5 text-heading font-medium text-muted-foreground"

export function Start({
  now,
  groups,
  host,
  onProject,
  onAddProject,
  works,
  why,
  asks,
  engine,
  project,
  disabled,
  onWho,
  onOpen,
  instead,
  arc,
  first = false,
  onTry,
}: {
  /** It starts an Arc, as this asks; none for a Task. */
  arc?: NewArc
  /** That Arc is its Person's first, their main one (#3892). */
  first?: boolean
  /** Puts an example's words in the message box, for the Person to send. */
  onTry: (words: string) => void
  /** What the Window offers in its place, as a new tile's first screen
   * (`PaneProps.instead`): drawn under the phrase. */
  instead?: React.ReactNode
  /** The account it starts on. */
  now: HarnessView | undefined
  /** Whom it may start on, each Harness's accounts under its title. */
  groups: readonly WhoGroup[]
  /** The other machine its Pane is on, by its key; none for this one. */
  host: string | undefined
  /** Moves it to `project`, on the `same` machine as its Pane or
   * another. */
  onProject: (project: ProjectId, same: boolean) => void
  /** Opens "Add Project" in the Banda menu. */
  onAddProject?: () => void
  /** Where it will work, its Project's folder or a Copy of its own, as
   * `WorksIn` draws it (ADR 0145): the quiet line's start. */
  works?: React.ReactNode
  /** Why it starts on this account, when that needs saying: the default
   * is out. */
  why?: string
  /** What its mode asks about, in the quiet line's words; none for one
   * that never asks. */
  asks?: string
  engine: Engine
  project: ProjectId
  disabled: boolean
  onWho: (account: string) => void
  /** Opens one of the Project's Threads instead. */
  onOpen: (pane: PaneState) => void
}) {
  const [open, setOpen] = useState(false)
  const recent = useRecent(engine, project)
  // While no Agent is ready, what sets one up stands in place of any
  // start, an Arc's too.
  const [connect] = useSlot("task.connect")
  const gate = (start: React.ReactNode) =>
    connect ? (
      <connect.Fill
        engine={engine}
        startsOn={now?.id}
        // The Thread starts on the one the Person made ready.
        onReady={(account) => account !== now?.id && onWho(account)}
        otherwise={start}
      />
    ) : (
      start
    )
  // Its Project, and the machine it starts on.
  const where = (
    <NewThreadBar
      engine={engine}
      project={project}
      host={host}
      disabled={disabled}
      phrase
      placed={arc !== undefined}
      onProject={onProject}
      onAddProject={onAddProject}
    />
  )
  // The first Arc hears every Project and lives in its own: nothing to
  // pick, so it says what it is for (#3892).
  if (arc && first)
    return gate(
      <div className="flex h-full flex-col items-center justify-center-safe gap-2 overflow-y-auto p-6 text-center">
        <ArcOrb className="size-9" />
        <p className="text-heading font-semibold">{FIRST_ARC}</p>
        <p className="text-ui text-muted-foreground">
          Tell it what you work on. It starts Tasks, leads them, and tells you
          here.
        </p>
        <div className="mt-2 flex flex-wrap justify-center gap-2">
          {TRIES.map((words) => (
            <Button
              key={words}
              variant="outline"
              size="sm"
              className="rounded-full font-normal"
              disabled={disabled}
              onClick={() => onTry(words)}
            >
              {words}
            </Button>
          ))}
        </div>
        {why && <Why>{why}</Why>}
      </div>
    )
  if (arc)
    return gate(
      <div className="flex h-full flex-col items-center justify-center-safe gap-4 overflow-y-auto p-6">
        <div className={PHRASE}>
          <span>New Arc that hears</span>
          {where}
        </div>
        {why && <Why>{why}</Why>}
        <p className="-mt-2 text-center text-meta text-muted-foreground">
          {arc.title && `Named “${arc.title}” · `}
          {arc.title ? "leads" : "Leads"} the Tasks it starts
        </p>
        {/* Where it works stays as it starts, as a Task's. */}
        {works && (
          <div className="-mt-3 flex justify-center text-meta text-muted-foreground">
            {works}
          </div>
        )}
      </div>
    )
  const start = (
    <div className="flex h-full flex-col items-center justify-center-safe gap-4 overflow-y-auto p-6">
      <div className={PHRASE}>
        <span>Write to</span>
        <Popover open={open} onOpenChange={setOpen}>
          <PopoverTrigger
            disabled={disabled || groups.length === 0}
            render={
              <Button
                variant="ghost"
                className={PHRASE_WORD}
                aria-label={`Account: ${now?.name ?? "none"}`}
              />
            }
          >
            {now && <Emblem of={now} className="size-4.5" />}
            {now?.name ?? "No account"}
            <ChevronDownIcon className="text-muted-foreground" />
          </PopoverTrigger>
          <PopoverContent side="bottom" className="w-80 gap-0 rounded-card p-1">
            <WhoMenu
              groups={groups}
              onPick={(row) => {
                setOpen(false)
                onWho(row.move.harness.id)
              }}
            />
          </PopoverContent>
        </Popover>
        <span>in</span>
        {where}
      </div>
      {why && <Why>{why}</Why>}
      {(works || asks) && (
        <div className="-mt-2 flex flex-wrap items-center justify-center text-meta text-muted-foreground">
          {works}
          {asks && (
            <span>
              {works
                ? `\u00b7\u00a0${asks}`
                : asks[0].toUpperCase() + asks.slice(1)}
            </span>
          )}
        </div>
      )}
      {instead}
      {recent.shown.length > 0 && (
        <Recent threads={recent.shown} count={recent.count} onOpen={onOpen} />
      )}
    </div>
  )
  return gate(start)
}

/** Why it starts on the account it does, under the phrase. */
function Why({ children }: { children: string }) {
  return (
    <p className="-mt-2 max-w-md text-center text-meta text-warning">
      {children}
    </p>
  )
}

/** The Project's latest Threads, read from its engine and followed. */
function useRecent(
  engine: Engine,
  project: ProjectId
): { shown: ListedThread[]; count: number } {
  const source = useMemo(
    () => threadsSource(engine, project),
    [engine, project]
  )
  const live = useLive(engine, project, source)
  const threads = live.state === "ready" ? live.view.tasks : undefined
  return useMemo(() => recentOf(threads ?? []), [threads])
}

/** Of a Project's Threads, those the start shows: the latest first, none
 * archived and no sub-agent's, and how many there are. */
export function recentOf(threads: readonly ListedThread[]): {
  shown: ListedThread[]
  count: number
} {
  const own = threads.filter((one) => !one.archived && !one.parent)
  const shown = [...own]
    .sort((a, b) => b.updated_at - a.updated_at)
    .slice(0, RECENT)
  return { shown, count: own.length }
}

function Recent({
  threads,
  count,
  onOpen,
}: {
  threads: readonly ListedThread[]
  count: number
  onOpen: (pane: PaneState) => void
}) {
  const now = useNow(60_000)
  return (
    <div className="flex w-full max-w-md flex-col gap-px">
      <div className="flex justify-between px-2 pb-1 text-meta text-muted-foreground">
        <span>Recent</span>
        {count > threads.length && <span>{count} in all</span>}
      </div>
      {threads.map((thread) => (
        <button
          key={thread.id}
          type="button"
          className="flex items-center gap-2 rounded-control px-2 py-1 text-left text-ui outline-none hover:bg-accent focus-visible:bg-accent"
          onClick={() => onOpen(threadPaneOf(thread))}
        >
          <MessageSquareIcon
            aria-hidden
            className="size-4 shrink-0 text-muted-foreground"
          />
          <span className="min-w-0 flex-1 truncate">
            {thread.title || "New Task"}
          </span>
          <span className="shrink-0 text-meta text-muted-foreground tabular-nums">
            {ago(thread.updated_at, now)}
          </span>
        </button>
      ))}
    </div>
  )
}
