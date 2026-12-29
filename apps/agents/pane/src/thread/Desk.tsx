/**
 * An Arc's own sections of its details (#5598, #5769), what this code
 * calls its desk. "For you" is all that waits for its Person
 * (`forYou`, the one list and the one count of it); "On it", the Tasks
 * it leads that work now, three at most; "Goals", the short
 * goal of each document in `goals/` of its Memory (ADR 0224), which its
 * engine reads (`agents.goals`); and "Keeping an eye on", what Banda
 * watches for it, each by its label with what its Agent meant in grey;
 * a line opens what the wait does (`eye.ts`) and the Stop of it alone.
 * It stands folded until opened, its sum how many, or how many give no
 * answer. A section with nothing in it is not drawn, but "For you", whose
 * sum then says so. A row leads to where the thing is: in its chat, the Task that
 * has it, or the goal's document.
 */
import { useContext, useEffect, useEffectEvent, useMemo, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type {
  Goal,
  Hears,
  ListedThread,
  ThreadId,
} from "@banda/contract/agents"
import { ThreadMark } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import {
  DetailsSection,
  ROW_HOVER,
  SectionFold,
} from "@banda/ui/components/thread-details"
import type { Started } from "@banda/ui/hooks/use-item"
import { useMinute, useNow } from "@banda/ui/hooks/use-now"
import { type ForYou, forYou } from "@banda/ui/lib/for-you"
import { subagentsSaid, worksWords } from "@banda/ui/lib/stand-words"
import { cn } from "@banda/ui/lib/utils"
import { problem } from "@banda/ui/lib/words"
import type { WindowApi } from "@banda/ui/module"
import { doesOf, lookOf, standOf } from "@banda/ui/status"
import { ChevronRightIcon, EyeIcon, EyeOffIcon, FlagIcon } from "lucide-react"
import type { ReactNode } from "react"
import { toast } from "@banda/ui/components/sonner"
import { AskMark } from "../asking/AskMark"
import { isNews, needsOf } from "../list/rows"
import { awayOf, type MachineShown } from "./ArcAway"
import { eyeFacts, keyOf, lineOf, type Watched } from "./eye"
import { grouped } from "./led"
import { ledOpens, useAllLed, useLed } from "./LedPane"

/** What is on an Arc's desk now. */
export type Desk = {
  /** The Arc, as its list has it. */
  arc: ListedThread
  forYou: ForYou[]
  onIt: Started[]
  /** How many Tasks it leads, at work or not. */
  leads: number
  /** All it started, archived and put off too: what one of them asks
   * is counted here or nowhere, in the line over the message box too. */
  started: readonly Started[]
  goals: readonly Goal[]
  eye: readonly Watched[]
  /** Opens the tab of all the Tasks it leads. */
  openLed: () => void
  /** Opens a Task it leads, as its Tasks tab does. */
  open: (task: Started) => void
  /** Opens a goal's document. */
  openGoal: (path: string) => void
  /** Stops it waiting on this one alone. */
  stop: (on: Watched) => void
  /** Has it hear these Projects from now, or every one; resolves whether
   * its engine took it, and a toast says why not. */
  hear: (hears: Hears) => Promise<boolean>
  /** What it waits on, read anew: a look that changed nothing wrote no
   * fact, so the list's last read may be older than its last look. */
  eyeNow: () => Promise<readonly Watched[]>
}

/** What a desk is made of: the Thread's engine and Project, the way to
 * run the window's actions, its own row as its list has it, and its
 * latest turn. */
export type DeskOf = {
  engine: Engine
  project: ProjectId
  run: WindowApi["run"] | undefined
  own: ListedThread | undefined
  turn: { id: string; state: string } | undefined
  /** How the window shows its machine: whether it is away (`awayOf`). */
  shown: MachineShown
}

const NO_GOALS: readonly Goal[] = []

/** The goals of Arc `arc`, as its engine reads them from their documents:
 * asked as the desk opens and each time `turn` changes, as a turn of its
 * ends, since its Agent writes them, and as its machine is back:
 * while it is `away`, those read last stay. None for no Arc, until they are
 * read, and from an engine that knows no goals. Banda keeps none: the
 * documents are the goals. */
function useGoals(
  engine: Engine,
  project: ProjectId,
  arc: string | null,
  turn: string | undefined,
  away: boolean
): readonly Goal[] {
  const [read, setRead] = useState<{ arc: string; goals: readonly Goal[] }>()
  useEffect(() => {
    if (!arc || away) return
    let gone = false
    engine.call("agents.goals", { thread: arc }, { project }).then(
      (goals) => !gone && setRead({ arc, goals }),
      () => undefined
    )
    return () => {
      gone = true
    }
  }, [engine, project, arc, turn, away])
  return read && read.arc === arc ? read.goals : NO_GOALS
}

/** The desk of the Arc `own`, as its list has it; none for a Task that is
 * no Arc. Its goals are read again as its latest `turn` starts or ends. */
export function useDesk({
  engine,
  project,
  run,
  own,
  turn,
  shown,
}: DeskOf): Desk | null {
  // Another member's Arc waits for them, not for its reader: it has the
  // card of any Task (#5370).
  const arc = own?.kind === "arc" && own.of === undefined ? own : undefined
  const led = useLed(arc?.id ?? null)
  const goals = useGoals(
    engine,
    project,
    arc?.id ?? null,
    turn && `${turn.id}:${turn.state}`,
    awayOf(shown) !== undefined
  )
  // Only an Arc's Thread looks again each minute.
  const now = useNow(60_000, arc !== undefined)
  const started = useAllLed(arc?.id ?? null)
  return useMemo(
    () =>
      // A window that lists nothing, as a popped-out Pane's, knows no led
      // Task: no desk there says that nothing waits.
      arc && led
        ? {
            arc,
            forYou: forYou(needsOf(arc), led, now),
            onIt:
              grouped(led, now).find(({ group }) => group === "Working")
                ?.tasks ?? [],
            leads: led.length,
            started,
            goals,
            eye: (arc.waits ?? []).filter((on) => !isNews(on)),
            openLed: () => run?.(...ledOpens(project, arc)),
            open: ({ project, listed }) =>
              run?.("pane.beside", { project, pane: listed.pane }),
            openGoal: (file) =>
              run?.("show.file@1", { file, project, line: null }),
            stop: ({ source, subject }) => {
              const one = { thread: arc.id as ThreadId, source, subject }
              engine
                .command("agents.stop_waiting", one, project)
                .catch((error: unknown) =>
                  toast.error(problem(error, "Stop waiting"))
                )
            },
            hear: (hears) => {
              const task = arc.id as ThreadId
              const ask = {
                task,
                arc: true,
                // None named is every Project.
                ...(hears !== "every" && { hears: hears.projects }),
              }
              return engine.command("agents.make_arc", ask, project).then(
                () => true,
                (error: unknown) => {
                  toast.error(problem(error, "Change what it hears"))
                  return false
                }
              )
            },
            eyeNow: () =>
              engine
                .call("agents.tasks", { task: arc.id }, { project })
                .then(({ tasks }) => tasks[0]?.waits ?? []),
          }
        : null,
    [arc, led, started, goals, now, run, project, engine]
  )
}

/** A line of the desk: a sign, its words, and what is said under them in
 * grey. A button where it leads somewhere. */
function Line({
  sign,
  under,
  below,
  onClick,
  title,
  children,
  ...data
}: {
  sign: ReactNode
  under?: ReactNode
  /** What it opens, under the line. */
  below?: ReactNode
  onClick?: () => void
  title?: string
  children: ReactNode
  "data-eye"?: string
  "aria-expanded"?: boolean
}) {
  const look =
    "flex w-full items-start gap-2 rounded-control px-2 py-1.5 text-left text-ui"
  const inner = (
    <>
      <span className="flex h-5 w-4 shrink-0 items-center justify-center [&_svg]:size-3.5">
        {sign}
      </span>
      <span className="min-w-0 flex-1 wrap-break-word">
        {children}
        {under && (
          <span className="block text-meta text-muted-foreground">{under}</span>
        )}
      </span>
    </>
  )
  return (
    <li data-eye={data["data-eye"]}>
      {onClick ? (
        <button
          type="button"
          title={title}
          aria-expanded={data["aria-expanded"]}
          className={cn(
            look,
            ROW_HOVER,
            "outline-none focus-visible:ring-2 focus-visible:ring-ring"
          )}
          onClick={onClick}
        >
          {inner}
        </button>
      ) : (
        <div className={look}>{inner}</div>
      )}
      {below}
    </li>
  )
}

const LIST = "flex flex-col gap-px"

/** How many Tasks "On it" shows: all it leads are one press away. */
const ON_IT_MOST = 3

/** "For you": each thing that waits, and how many they are. */
export function ForYouSection({
  list,
  onGo,
}: {
  list: readonly ForYou[]
  /** Goes to where one is: in the chat, or the Task that asks. */
  onGo: (one: ForYou) => void
}) {
  // Its count is quiet: the colour is on the signs of what waits.
  return (
    <DetailsSection name="For you" sum={list.length || "Nothing needed"}>
      {list.length > 0 && (
        <ol className={LIST}>
          {list.map((one) => (
            <Line
              key={one.id}
              sign={<AskMark />}
              under={
                one.task?.listed.title ??
                one.under ??
                (one.step ? undefined : (one.who ?? "Asked in this chat"))
              }
              title={one.task ? "Open its Task" : "Show in the chat"}
              onClick={one.task || one.item ? () => onGo(one) : undefined}
            >
              {one.words}
            </Line>
          ))}
        </ol>
      )}
    </DetailsSection>
  )
}

/** "On it": the Tasks it leads that work now, each with what it does; the
 * first few, as its head leads to all of them, "All 5 ›" (#5716). */
export function OnItSection({
  tasks,
  leads,
  onAll,
  onOpen,
}: {
  tasks: readonly Started[]
  /** How many it leads, at work or not. */
  leads: number
  /** Opens the tab of them all. */
  onAll: () => void
  onOpen: (task: Started) => void
}) {
  const now = useMinute()
  return (
    <DetailsSection
      name="On it"
      act={
        <button
          type="button"
          className="flex h-6 shrink-0 items-center gap-1 rounded-control px-2 text-meta text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50"
          onClick={onAll}
        >
          All {leads}
          <ChevronRightIcon aria-hidden className="size-3" />
        </button>
      }
    >
      {tasks.length > 0 && (
        <ul className={LIST}>
          {tasks.slice(0, ON_IT_MOST).map((task) => {
            const { listed } = task
            const on = listed.waitsOn?.find(({ news }) => !news)
            const does = doesOf(listed)
            return (
              <Line
                key={listed.id}
                sign={<ThreadMark listed={listed} {...lookOf(listed, now)} />}
                under={
                  standOf(listed, now) === "waits_on" && on
                    ? `Waits on ${on.label}`
                    : // Its Plan's step, where it keeps one; else what it
                      // does in plain words, and never a command itself.
                      (listed.plan?.doing ??
                      subagentsSaid(does, listed.subagents?.said) ??
                      worksWords(
                        does.kind === "execute" && does.on !== undefined
                          ? { ...does, on: "Runs a command" }
                          : does,
                        now
                      ))
                }
                title="Open the Task"
                onClick={() => onOpen(task)}
              >
                {listed.title}
              </Line>
            )
          })}
        </ul>
      )}
    </DetailsSection>
  )
}

/** "Goals": where the Arc and its Person are going, the short goal of
 * each document. A row opens its document, where the Person may: one who
 * does not administer the Arc's machine is given no path, and reads the
 * short goal alone. */
export function GoalsSection({
  goals,
  onOpen,
}: {
  goals: readonly Goal[]
  onOpen: (path: string) => void
}) {
  // Open, they are counted by the look.
  const folded = useContext(SectionFold)?.open === false
  return (
    <DetailsSection name="Goals" sum={folded && goals.length}>
      <ul className={LIST}>
        {goals.map(({ goal, path }, index) => (
          <Line
            key={path ?? index}
            sign={<FlagIcon className="text-muted-foreground" />}
            title="Open the goal's document"
            onClick={path ? () => onOpen(path) : undefined}
          >
            {goal}
          </Line>
        ))}
      </ul>
    </DetailsSection>
  )
}

/** "Keeping an eye on": what Banda watches for it, by each one's label,
 * with what its Agent said it watches for under it, or in grey that it
 * gives no answer. A line opens what the wait does, and its Stop. */
export function EyeSection({
  waits,
  away,
  onStop,
  now: readNow,
}: {
  waits: readonly Watched[]
  /** Its machine is away, so nothing can be stopped. */
  away: boolean
  onStop: (on: Watched) => void
  /** Reads them anew. */
  now: () => Promise<readonly Watched[]>
}) {
  const now = useMinute()
  const [open, setOpen] = useState<string>()
  // A look that changed nothing writes no event, so the list's row grows
  // old: while they show, they are read anew each minute and as the list
  // says them again, and that read stands until the list says another.
  const said = JSON.stringify(waits)
  const [read, setRead] = useState<{
    said: string
    waits: readonly Watched[]
  }>()
  const reads = useEffectEvent(() => readNow())
  useEffect(() => {
    if (away) return
    let gone = false
    reads().then(
      (waits) => gone || setRead({ said, waits }),
      () => undefined
    )
    return () => {
      gone = true
    }
  }, [said, now, away])
  const fresh = read?.said === said ? read.waits : undefined
  const shown = waits.map(
    (listed) => fresh?.find((one) => keyOf(one) === keyOf(listed)) ?? listed
  )
  const mute = shown.filter((on) => on.silent_since !== undefined).length
  const toggle = (key: string) => setOpen(open === key ? undefined : key)
  return (
    <DetailsSection
      name="Keeping an eye on"
      sum={mute > 0 ? `${mute} of ${shown.length} no answer` : shown.length}
    >
      <ul className={LIST}>
        {shown.map((on) => {
          const key = keyOf(on)
          const silent = on.silent_since !== undefined
          const [says, under] = lineOf(on, now)
          const facts = eyeFacts(on, now)
          // A line opens where it has facts: only an engine that knows a
          // Stop of one wait says them, so its Stop is never an older
          // engine's Stop of them all.
          const opens = facts.length > 0
          // Shut, its words are one line; opened, they are whole. A line
          // that opens nothing stays whole, as nothing else would say it.
          const cut = (words: string) =>
            open === key || !opens ? (
              words
            ) : (
              <span className="block truncate">{words}</span>
            )
          const Sign = silent ? EyeOffIcon : EyeIcon
          return (
            <Line
              key={key}
              data-eye={on.label}
              aria-expanded={open === key}
              sign={<Sign className="text-muted-foreground" />}
              under={under && (silent ? under : cut(under))}
              title={opens ? "What it does" : undefined}
              onClick={opens ? () => toggle(key) : undefined}
              below={
                open === key && (
                  <dl className="mr-3 ml-8 flex min-w-0 flex-col gap-1 pb-1.5 text-meta">
                    {facts.map(([name, says]) => (
                      <div key={name} className="flex gap-2">
                        <dt className="w-20 shrink-0 text-muted-foreground">
                          {name}
                        </dt>
                        <dd className="min-w-0 flex-1 wrap-break-word">
                          {says}
                        </dd>
                      </div>
                    ))}
                    {!away && (
                      <Button
                        variant="ghost"
                        size="xs"
                        className="-ml-2 self-start text-muted-foreground"
                        onClick={() => onStop(on)}
                      >
                        Stop
                      </Button>
                    )}
                  </dl>
                )
              }
            >
              {cut(says)}
            </Line>
          )
        })}
      </ul>
    </DetailsSection>
  )
}
