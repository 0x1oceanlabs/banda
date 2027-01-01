/**
 * What the Banda menu looks into of a Task that asks nothing (ADR 0233,
 * decision 4): how it stands and its Plan, and what one does to it from
 * there. What is typed is written to it, by Enter on the row that says so.
 */
import type { ProjectId } from "@banda/contract"
import type { ThreadId, ThreadView } from "@banda/contract/agents"
import { useWrittenFrom } from "@banda/core/react"
import { READ_AGAIN, useLive } from "@banda/ui/hooks/use-live"
import { useMinute } from "@banda/ui/hooks/use-now"
import {
  callWordOf,
  subagentsSaid,
  worksWords,
} from "@banda/ui/lib/stand-words"
import { dayAt, hourOf, short, wakes } from "@banda/ui/lib/words"
import type { Did, FindProps, Led, MenuRow, Over } from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import {
  asleep,
  doesOf,
  mayChange,
  STAND_WORDS,
  standOf,
} from "@banda/ui/status"
import {
  AlarmClockIcon,
  ArrowRightIcon,
  EyeIcon,
  RotateCcwIcon,
  SendIcon,
  SquareIcon,
} from "lucide-react"
import { useLayoutEffect, useMemo, useRef } from "react"
import { draftIn } from "../thread/ask-about"
import { sinceOf } from "../thread/led"
import { stopTurn, toStop } from "../thread/turns"
import { TaskPlan } from "../thread/TaskPlan"
import { writeTo } from "../thread/wrote-to"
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
      Find: (props) => <LooksIn {...props} opened={item} />,
    },
  }
}

/** What of its Task changes what is shown or done here. */
const CHANGES = [
  "thread.planned",
  "turn.queued",
  "turn.started",
  "turn.ended",
  "thread.can",
  "thread.archived",
  "thread.rewound",
  "thread.deleted",
]

/** What it is asked to do here, once: each is done where the Task is. */
export type Doing = {
  send: (words: string) => Promise<unknown>
  retry: (turn: string) => Promise<unknown>
  stop: (turn: string) => Promise<unknown>
}

/** Words on their way, `sent`. Refused, the field has them still; once the
 * Person is not `here`, `keep` has them. */
export async function keptUnsent(
  sent: Promise<void>,
  here: () => boolean,
  keep: () => void
): Promise<void> {
  try {
    await sent
  } catch (error) {
    if (!here()) keep()
    throw error
  }
}

function LooksIn({
  at: { engine, project },
  opened,
  of: item = opened,
  words,
  found,
}: FindProps & { opened: Listed }) {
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
  const here = useRef(true)
  useLayoutEffect(() => {
    here.current = true
    return () => void (here.current = false)
  }, [])
  const rows = useMemo(() => {
    const doing: Doing = {
      send: (text) =>
        keptUnsent(
          writeTo(engine, project, thread, text, from),
          () => here.current,
          () => draftIn(project, thread, text)
        ),
      retry: (turn) => engine.command("agents.retry", { turn }, project),
      stop: (turn) => stopTurn(engine, turn, project),
    }
    return inRows(item, view?.turns, words, now, project, doing)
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
                steps={plan}
                most={5}
                working={standOf(item, now) === "working"}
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

/** How it stands and since when, and what its Agent does now. */
export function standsIn(item: Listed, now: number): string {
  const stand = standOf(item, now)
  const until = item.later?.until
  if (stand === "later")
    return until ? `Later, until ${wakes(until, now)}` : STAND_WORDS.later
  const since = short(sinceOf(item, now), now)
  if (stand !== "working")
    return [callWordOf(item, now) ?? STAND_WORDS[stand], since].join(" · ")
  const what = doesOf(item)
  const does =
    subagentsSaid(what, item.subagents?.said) ?? worksWords(what, now)
  const working = since === "now" ? "Working" : `Working for ${since}`
  return does === "Working" ? working : `${working} · ${does}`
}

/** What is done to it here: the words typed sent to it; else the way there
 * and, once its turns are read, one tried again or stopped as its engine
 * lets it, and the Task put off. */
export function inRows(
  item: Listed,
  turns: ThreadView["turns"] | undefined,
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
  const open: MenuRow = {
    id: id("open"),
    title: "Open the Task",
    icon: <ArrowRightIcon />,
    run: (window) => showTask(window, project, item.id),
  }
  // All at once, so none comes between the Person's eye and their key.
  if (!turns) return [open]
  const again = turns.findLast((turn) => turn.can.retry)
  const stops = toStop(turns)
  // Each comes and goes with its turn: by hand alone, so none is done in
  // another's place.
  const rows: MenuRow[] = [open]
  if (again)
    rows.push({
      id: id("retry"),
      byHand: true,
      title: "Try again",
      icon: <RotateCcwIcon />,
      verb: "Try again",
      here: async () => {
        await retry(again.id)
        return did("Trying again")
      },
    })
  if (stops)
    rows.push({
      id: id("stop"),
      byHand: true,
      title: "Stop",
      icon: <SquareIcon />,
      verb: "Stop",
      here: async () => {
        await stop(stops.id)
        return did("Stopped")
      },
    })
  if (!asleep(item, now)) {
    const until = dayAt(now, 1, 9, 0)
    rows.push({
      id: id("later"),
      byHand: true,
      title: "Put off until tomorrow",
      detail: hourOf(until),
      icon: <AlarmClockIcon />,
      verb: "Put off",
      run: (window) =>
        window.run("task.later", { project, item: item.id, until }),
    })
  }
  return rows
}
