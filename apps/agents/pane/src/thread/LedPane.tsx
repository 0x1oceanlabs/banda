/**
 * The Tasks tab of an Arc, `agents.led` (#3886; #2742, row 69): the Tasks
 * it leads, beside its chat, in four groups (`led.ts`). A row says how its
 * Task stands, its name, its Project's sign and since when; a click opens
 * the Task as a tab of the Arc's card, where the Person answers its Questions
 * (`pane.beside`). It reads what the window lists (`useStarted`) and asks
 * no engine, so it keeps nothing and shows Tasks of every Project and
 * machine. A machine
 * that does not answer is named under them.
 *
 * It opens by itself in the new window once an Arc leads a Task, as a Crew
 * does, and closed, it stays closed: the button at the Arc's head
 * (`LedButton`) brings it back.
 */
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { ThreadId } from "@banda/contract/agents"
import { useMachines, useRun } from "@banda/core/react"
import { ThreadMark } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { ScrollArea } from "@banda/ui/components/scroll-area"
import { type Started, useStarted } from "@banda/ui/hooks/use-item"
import { useMinute } from "@banda/ui/hooks/use-now"
import { kept } from "@banda/ui/lib/kept"
import { cn } from "@banda/ui/lib/utils"
import { short } from "@banda/ui/lib/words"
import type { Action } from "@banda/ui/module"
import { definePane, type Listed, paneOf, type PaneProps } from "@banda/ui/pane"
import { asleep, lookOf } from "@banda/ui/status"
import { ListTodoIcon } from "lucide-react"
import { useCallback, useEffect, useMemo } from "react"
import { FADES } from "../entries/parts/RowTrigger"
import { textOf } from "../list/answering"
import { Centered } from "./Centered"
import { grouped, ledOf, sinceOf } from "./led"
import { openWords } from "./screens"

/** What the Pane shows: the Tasks that Arc `thread` leads. */
export type LedArgs = { thread: ThreadId }

/** The action that opens an Arc's Tasks beside it. */
export const OPEN_LED = "agents.led.open"

export const ledPane = definePane<LedArgs>({
  // A literal, which the window's kind checker reads.
  kind: "agents.led",
  name: "Tasks",
  title: () => "Tasks",
  icon: ListTodoIcon,
  elsewhere: true,
  Pane: LedPane,
})

/** Opens the Tasks Arc `thread` leads beside it, in the Group of the
 * Thread whose Agent is `agent`; `quiet`, as it opens by itself, leaves
 * the focus where it is. Unlisted: the button at an Arc's head runs it. */
export const openLed: Action = {
  id: OPEN_LED,
  title: "Open the Tasks an Arc leads beside it",
  section: "Tasks",
  unlisted: true,
  run: (window, args) => {
    const [project, thread, agent, quiet] = [
      "project",
      "thread",
      "agent",
      "quiet",
    ].map((key) => textOf(args, key))
    if (!project || !thread) return
    window.open(paneOf(ledPane, { thread }), project as ProjectId, {
      again: false,
      ...(agent && { beside: agent }),
      ...(quiet && { focus: false }),
    })
  },
}

/** The Arcs whose Tasks opened by themselves in this window, by id: a
 * convenience of the device, lost with its storage. */
const opened = kept(
  "banda.agents.led-opened",
  (value): value is true => value === true
)

/** The Tasks Arc `arc` leads, as the window lists them now, less those
 * its Person archived; none for no Arc, and `null` where the window gives
 * no Items, so no one knows. The one place its tab's button and its desk
 * read them. */
export function useLed(arc: string | null): Started[] | null {
  const started = useStarted(arc)
  return useMemo(
    () => (started === null ? null : ledOf(started ?? [])),
    [started]
  )
}

/** Those the Arc `arc` started that call no one at `now`: its Person
 * archived them or put them off. What they ask waits nowhere on the
 * Arc's desk, nor in the line over its message box. */
export function useQuiet(arc: string | null, now: number): Started[] {
  const started = useStarted(arc)
  return useMemo(
    () =>
      (started ?? []).filter(
        ({ listed }) => listed.archived || asleep(listed, now)
      ),
    [started, now]
  )
}

/** The button at an Arc's head in the new window's card: how many Tasks it
 * leads, and the way to their tab. Drawn only for the Arc on screen, it
 * is what opens the tab by itself, once. */
export function LedButton({
  project,
  arc: { id: thread, agent },
}: {
  project: ProjectId
  arc: Listed
}) {
  const run = useRun()
  const count = useLed(thread)?.length ?? 0
  const open = useCallback(
    (quiet: boolean) =>
      run(OPEN_LED, {
        project,
        thread,
        ...(agent && { agent }),
        ...(quiet && { quiet: "1" }),
      }),
    [run, project, thread, agent]
  )
  const leads = count > 0
  useEffect(() => {
    if (!leads || opened.read()[thread]) return
    opened.put(thread, true)
    open(true)
  }, [leads, thread, open])
  return (
    <Button
      variant="ghost"
      size={leads ? "xs" : "icon-xs"}
      aria-label="The Tasks it leads"
      title="The Tasks it leads"
      className={cn("shrink-0 text-muted-foreground", leads && "px-1.5")}
      onClick={() => open(false)}
    >
      <ListTodoIcon />
      {leads && <span className="font-normal tabular-nums">{count}</span>}
    </Button>
  )
}

function LedPane({ args, run }: PaneProps<LedArgs>) {
  const started = useStarted(args.thread)
  const machines = useMachines()
  const now = useMinute()
  // What a click does, as the window draws the Arc's Group: a tab of its
  // card in the new window, a Pane beside it in the old.
  const words = run && openWords("tab")
  const projects = useMemo(
    () =>
      new Map(
        machines?.flatMap(({ projects }) =>
          projects.map((project) => [project.id, project] as const)
        )
      ),
    [machines]
  )
  // A Pane popped out has a window of its own, which lists nothing.
  if (started === null)
    return (
      <Centered>
        <p className="text-ui text-muted-foreground">
          Its Tasks show in Banda's window.
        </p>
      </Centered>
    )
  // Its list was not read yet: to say it leads none would be a guess.
  if (!started) return null
  const led = ledOf(started)
  const silent = (machines ?? []).flatMap(({ state, named }) =>
    state === "away" && named ? [named.name] : []
  )
  return (
    <ScrollArea className="h-full">
      <div className="flex flex-col px-2 py-1">
        {led.length === 0 && (
          <p className="px-2 py-3 text-ui text-muted-foreground">
            It leads no Task now.
          </p>
        )}
        {grouped(led, now).map(({ group, tasks }) => (
          <section key={group} aria-label={group}>
            <h3 className="px-2 pt-3 pb-1 text-meta text-muted-foreground">
              {group} <span className="opacity-70">{tasks.length}</span>
            </h3>
            {tasks.map((task) => (
              <Row
                key={task.listed.id}
                task={task}
                project={projects.get(task.project)}
                quiet={group === "Working"}
                now={now}
                words={words}
                onOpen={() =>
                  run?.("pane.beside", {
                    project: task.project,
                    pane: task.listed.pane,
                  })
                }
              />
            ))}
          </section>
        ))}
        {silent.map((name) => (
          <p key={name} className="px-2 pt-3 text-meta text-muted-foreground">
            {name} does not answer. Its Tasks stand as it last said.
          </p>
        ))}
      </div>
    </ScrollArea>
  )
}

function Row({
  task: { listed },
  project,
  quiet,
  now,
  words,
  onOpen,
}: {
  task: Started
  project: ProjectSummary | undefined
  /** At work, it asks nothing of the Person, so it stands back. */
  quiet: boolean
  now: number
  /** What a click does, shown in its time's place; none where it does
   * nothing. */
  words: string | undefined
  onOpen: () => void
}) {
  return (
    <button
      type="button"
      data-led={listed.id}
      title={listed.calls ?? listed.title}
      className="group/led flex h-8 w-full min-w-0 items-center gap-2 rounded-control px-2 text-left text-ui outline-none hover:bg-muted/60 focus-visible:ring-3 focus-visible:ring-ring/50"
      onClick={onOpen}
    >
      <ThreadMark listed={listed} {...lookOf(listed, now)} />
      <span
        className={cn(
          "min-w-0 flex-1",
          FADES,
          quiet && "text-muted-foreground"
        )}
      >
        {listed.title}
      </span>
      {/* One the machines list no more, as archived, has no sign here:
          the empty one would say it is in no Project. */}
      {project && <ProjectSign project={project} size={14} />}
      {/* The pointer or the focus shows what a click does in its time's
          place, as a sub-agent's row does. */}
      <span
        className={cn(
          "shrink-0 text-meta text-muted-foreground tabular-nums",
          words && "group-hover/led:hidden group-focus-visible/led:hidden"
        )}
      >
        {short(sinceOf(listed, now), now)}
      </span>
      {words && (
        <span className="hidden shrink-0 text-meta text-muted-foreground group-hover/led:inline group-focus-visible/led:inline">
          {words}
        </span>
      )}
    </button>
  )
}
