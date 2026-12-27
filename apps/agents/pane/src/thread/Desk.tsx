/**
 * An Arc's desk (#5598): what its details card holds before the modules'
 * rows, in five sections. "For you" is all that waits for its Person
 * (`forYou`, the one list and the one count of it); "On it", the Tasks
 * it leads that work now; its Plan, as any Task's; "Goals", the short
 * goal of each document in `goals/` of its Memory (ADR 0224), which its
 * engine reads (`agents.goals`); and "Keeping an eye on", what Banda
 * watches for it, each by its label with what its Agent meant in grey.
 * A section with nothing in it is not drawn, but "For you", which then
 * says so. A row leads to where the thing is: in its chat, the Task that
 * has it, or the goal's document.
 */
import { useEffect, useMemo, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Goal, ListedThread } from "@banda/contract/agents"
import { ThreadMark } from "@banda/ui/components/banda-mark"
import { DetailsSection, ROW_HOVER } from "@banda/ui/components/thread-details"
import type { Started } from "@banda/ui/hooks/use-item"
import { useMinute, useNow } from "@banda/ui/hooks/use-now"
import { type ForYou, forYou } from "@banda/ui/lib/for-you"
import { subagentsSaid, worksWords } from "@banda/ui/lib/stand-words"
import { cn } from "@banda/ui/lib/utils"
import type { WindowApi } from "@banda/ui/module"
import { doesOf, lookOf, standOf } from "@banda/ui/status"
import { CircleDotIcon, EyeIcon, FlagIcon } from "lucide-react"
import type { ReactNode } from "react"
import { isNews, needsOf } from "../list/rows"
import { grouped } from "./led"
import { useAllLed, useLed } from "./LedPane"

/** What Banda watches for a Task, as its list says each. */
type Watched = NonNullable<ListedThread["waits"]>[number]

/** What is on an Arc's desk now. */
export type Desk = {
  forYou: ForYou[]
  onIt: Started[]
  /** How many Tasks it leads, at work or not. */
  leads: number
  /** All it started, archived and put off too: what one of them asks
   * is counted here or nowhere, in the line over the message box too. */
  started: readonly Started[]
  goals: readonly Goal[]
  eye: readonly Watched[]
  /** Opens a Task it leads, as its Tasks tab does. */
  open: (task: Started) => void
  /** Opens a goal's document. */
  openGoal: (path: string) => void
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
}

const NO_GOALS: readonly Goal[] = []

/** The goals of Arc `arc`, as its engine reads them from their documents:
 * asked as the desk opens and each time `turn` changes, as a turn of its
 * ends, since its Agent writes them. None for no Arc, until they are
 * read, and from an engine that knows no goals. Banda keeps none: the
 * documents are the goals. */
function useGoals(
  engine: Engine,
  project: ProjectId,
  arc: string | null,
  turn: string | undefined
): readonly Goal[] {
  const [read, setRead] = useState<{ arc: string; goals: readonly Goal[] }>()
  useEffect(() => {
    if (!arc) return
    let gone = false
    engine.call("agents.goals", { thread: arc }, { project }).then(
      (goals) => !gone && setRead({ arc, goals }),
      () => undefined
    )
    return () => {
      gone = true
    }
  }, [engine, project, arc, turn])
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
}: DeskOf): Desk | null {
  // Another member's Arc waits for them, not for its reader: it has the
  // card of any Task (#5370).
  const arc = own?.kind === "arc" && own.of === undefined ? own : undefined
  const led = useLed(arc?.id ?? null)
  const goals = useGoals(
    engine,
    project,
    arc?.id ?? null,
    turn && `${turn.id}:${turn.state}`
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
            forYou: forYou(needsOf(arc), led, now),
            onIt:
              grouped(led, now).find(({ group }) => group === "Working")
                ?.tasks ?? [],
            leads: led.length,
            started,
            goals,
            eye: (arc.waits ?? []).filter((on) => !isNews(on)),
            open: ({ project, listed }) =>
              run?.("pane.beside", { project, pane: listed.pane }),
            openGoal: (file) =>
              run?.("show.file@1", { file, project, line: null }),
          }
        : null,
    [arc, led, started, goals, now, run, project]
  )
}

/** Whether `desk` is one to draw, its Plan aside: something is on it, or
 * its Arc leads a Task, so a desk that emptied as its Tasks ended stays
 * and says that nothing is needed. An Arc nobody gave anything has none. */
export const deskHolds = ({ forYou, leads, goals, eye }: Desk): boolean =>
  forYou.length + leads + goals.length + eye.length > 0

/** A line of the desk: a sign, its words, and what is said under them in
 * grey. A button where it leads somewhere. */
function Line({
  sign,
  under,
  onClick,
  title,
  children,
  ...data
}: {
  sign: ReactNode
  under?: ReactNode
  onClick?: () => void
  title?: string
  children: ReactNode
  "data-eye"?: string
}) {
  const look =
    "flex w-full items-start gap-2 rounded-control px-2 py-1 text-left text-ui"
  const inner = (
    <>
      <span className="flex h-5 w-4 shrink-0 items-center justify-center [&_svg]:size-3.5">
        {sign}
      </span>
      <span className="min-w-0 flex-1 wrap-break-word">
        {children}
        {under && (
          <span className="block pt-px pb-0.5 text-meta text-muted-foreground">
            {under}
          </span>
        )}
      </span>
    </>
  )
  return (
    <li {...data}>
      {onClick ? (
        <button
          type="button"
          title={title}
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
    </li>
  )
}

const LIST = "flex flex-col pb-0.5"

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
    <DetailsSection name="For you" sum={list.length > 0 && list.length}>
      {list.length === 0 ? (
        <p className="px-2 py-1 text-ui text-muted-foreground">
          Nothing needed.
        </p>
      ) : (
        <ol className={LIST}>
          {list.map((one) => (
            <Line
              key={one.id}
              sign={<CircleDotIcon className="text-attention" />}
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

/** "On it": the Tasks it leads that work now, each with what it does. */
export function OnItSection({
  tasks,
  onOpen,
}: {
  tasks: readonly Started[]
  onOpen: (task: Started) => void
}) {
  const now = useMinute()
  return (
    <DetailsSection name="On it">
      <ul className={LIST}>
        {tasks.map((task) => {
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
  return (
    <DetailsSection name="Goals">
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
 * with what its Agent said it watches for under it. */
export function EyeSection({ waits }: { waits: readonly Watched[] }) {
  return (
    <DetailsSection name="Keeping an eye on">
      <ul className={LIST}>
        {waits.map(({ label, words }, index) => (
          <Line
            key={index}
            data-eye={label}
            sign={<EyeIcon className="text-muted-foreground" />}
            under={words}
          >
            {label}
          </Line>
        ))}
      </ul>
    </DetailsSection>
  )
}
