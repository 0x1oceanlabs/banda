/**
 * What the Banda menu looks into of a Task that asks nothing (ADR 0233,
 * decision 4): how it stands and its Plan, and what one does to it from
 * there. What is typed is written to it, by Enter on the row that says so.
 */
import { newId, type ProjectId } from "@banda/contract"
import type { ThreadId, ThreadView } from "@banda/contract/agents"
import { useWrittenFrom } from "@banda/core/react"
import { useItem } from "@banda/ui/hooks/use-item"
import { READ_AGAIN, useLive } from "@banda/ui/hooks/use-live"
import { useMinute } from "@banda/ui/hooks/use-now"
import { callWordOf, worksWords } from "@banda/ui/lib/stand-words"
import { dayAt, hourOf, short } from "@banda/ui/lib/words"
import type { Did, FindProps, Led, MenuRow, Over } from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import {
  asleep,
  atOf,
  doesOf,
  mayChange,
  STAND_WORDS,
  standOf,
  wokeAt,
} from "@banda/ui/status"
import {
  AlarmClockIcon,
  ArrowRightIcon,
  EyeIcon,
  RotateCcwIcon,
  SendIcon,
  SquareIcon,
} from "lucide-react"
import { useLayoutEffect, useMemo } from "react"
import { stopTurn } from "../thread/turns"
import { TaskPlan } from "../thread/TaskPlan"
import { wroteTo } from "../thread/wrote-to"
import { showTask } from "./answering"

/** The way into `item`, beside what Enter does; none for one put away, whose
 * machine is away, or that its Person only reads. */
export function looksIn(item: Listed, project: ProjectId): Led | undefined {
  if (item.archived || item.away || !mayChange(item)) return undefined
  return {
    title: "Look inside",
    icon: <EyeIcon />,
    beside: true,
    inside: {
      id: `agents.in.${item.id}`,
      label: item.title,
      on: project,
      Find: (props) => <LooksIn {...props} item={item} />,
    },
  }
}

/** What of its Task changes what is shown or done here. */
const CHANGES = [
  "thread.planned",
  "turn.queued",
  "turn.started",
  "turn.ended",
  "thread.deleted",
]

/** What it is asked to do here, once: each is done where the Task is. */
export type Doing = {
  send: (words: string) => Promise<unknown>
  retry: (turn: string) => Promise<unknown>
  stop: (turn: string) => Promise<unknown>
}

function LooksIn({
  at: { engine, project },
  item: opened,
  words,
  found,
}: FindProps & { item: Listed }) {
  const item = useItem(project, opened.id) ?? opened
  const thread = opened.id as ThreadId
  const source = useMemo(
    () => ({
      // Its last turns alone, with those that wait or run.
      read: () =>
        engine.call(
          "agents.task",
          { thread, latest: 1, joins: true, joins_turns: true },
          { project }
        ),
      filter: { module: "agents", subject: thread, kinds: CHANGES },
      apply: () => READ_AGAIN,
    }),
    [engine, project, thread]
  )
  const live = useLive(engine, project, source)
  const view = live.state === "ready" ? live.view : undefined
  const from = useWrittenFrom(project, opened.pane)
  const now = useMinute()
  const rows = useMemo(() => {
    const doing: Doing = {
      send: async (text) => {
        await engine.commandAt(
          "agents.send",
          { thread, text, from },
          project,
          newId(),
          { once: true }
        )
        wroteTo.put(thread, true)
      },
      retry: (turn) => engine.command("agents.retry", { turn }, project),
      stop: (turn) => stopTurn(engine, turn, project),
    }
    return inRows(item, view?.turns ?? NO_TURNS, words, now, project, doing)
  }, [engine, project, thread, from, item, view, words, now])
  const plan = view?.task.plan
  const over = useMemo(
    (): Over => ({
      typed: true,
      placeholder: "Write to this Task",
      head: (
        <>
          <p className="text-ui text-muted-foreground">{standsIn(item, now)}</p>
          {plan && plan.length > 0 && (
            <div className="-mx-2">
              <TaskPlan
                // Its steps are read here; the Task is where they lead.
                steps={plan.map((step) => ({ ...step, at: undefined }))}
                working={standOf(item, now) === "working"}
                onGo={() => {}}
              />
            </div>
          )}
        </>
      ),
    }),
    [item, now, plan]
  )
  useLayoutEffect(() => found(rows, false, over), [found, rows, over])
  return null
}

const NO_TURNS: ThreadView["turns"] = []

/** How it stands and since when, and what its Agent does now. */
export function standsIn(item: Listed, now: number): string {
  const stand = standOf(item, now)
  const since = short(
    atOf({ listed: item, stand, woke: wokeAt(item, now) }),
    now
  )
  if (stand !== "working")
    return [callWordOf(item, now) ?? STAND_WORDS[stand], since].join(" · ")
  const does = worksWords(doesOf(item), now)
  const working = since === "now" ? "Working" : `Working for ${since}`
  return does === "Working" ? working : `${working} · ${does}`
}

/** What is done to it here: the words typed sent to it; else the way there,
 * its turn tried again or stopped as its engine lets one, and put off. */
export function inRows(
  item: Listed,
  turns: ThreadView["turns"],
  words: string,
  now: number,
  project: ProjectId,
  { send, retry, stop }: Doing
): MenuRow[] {
  const id = (what: string) => `agents.in.${item.id}.${what}`
  const did = (said: string): Did => ({ did: said, back: true })
  if (words)
    return [
      {
        id: id("send"),
        title: `“${words}”`,
        icon: <SendIcon />,
        whole: true,
        verb: "Send",
        here: async () => {
          await send(words)
          return did(`Sent to ${item.title}`)
        },
      },
    ]
  const again = turns.findLast((turn) => turn.can.retry)
  const stops =
    turns.findLast((turn) => turn.can.stop && turn.state === "running") ??
    turns.findLast((turn) => turn.can.stop)
  const tomorrow = dayAt(now, 1, 9, 0)
  return [
    {
      id: id("open"),
      title: "Open the Task",
      icon: <ArrowRightIcon />,
      run: (window) => showTask(window, project, item.id),
    },
    ...(again
      ? [
          {
            id: id("retry"),
            title: "Try again",
            icon: <RotateCcwIcon />,
            verb: "Try again",
            here: async () => {
              await retry(again.id)
              return did("Trying again")
            },
          },
        ]
      : []),
    ...(stops
      ? [
          {
            id: id("stop"),
            title: "Stop",
            detail: "What is written stays",
            icon: <SquareIcon />,
            verb: "Stop",
            here: async () => {
              await stop(stops.id)
              return did("Stopped")
            },
          },
        ]
      : []),
    ...(asleep(item, now)
      ? []
      : [
          {
            id: id("later"),
            title: "Put off until tomorrow",
            detail: hourOf(tomorrow),
            icon: <AlarmClockIcon />,
            verb: "Put off",
            run: (window) =>
              window.run("task.later", {
                project,
                item: item.id,
                until: tomorrow,
              }),
          } satisfies MenuRow,
        ]),
  ]
}
