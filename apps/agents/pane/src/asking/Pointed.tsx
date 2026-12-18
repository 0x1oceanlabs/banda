/**
 * Another Task's Question where an Agent pointed at it in its own reply
 * (#3493; ADR 0191, decision 4): read in its own Task by its ids, never a
 * copy, and drawn as that Task's chat draws it, with the Task's name
 * first. While it waits, its card, answered here by the one door,
 * `agents.answer` in its Project; then its line; a quiet line where its
 * Task is gone or out of reach.
 *
 * One of a Project on another machine than this Task's (#4091) its own
 * engine reads there, `agents.pointed`, and the Window's run answers, as
 * a toast's Answer does: no Pane's act reaches another machine's Project
 * (ADR 0106, law 3). Where that machine does not answer `pointed`, as one
 * from before, its line.
 *
 * While it waits, its card says so to its Thread, which counts it on the
 * line over the composer and hands it the keys while it is in sight
 * (#4099).
 */
import {
  Lost,
  Refused,
  Unreachable,
  type Engine,
  type ProjectId,
} from "@banda/contract"
import {
  type Pointed as PointedView,
  type Pointer,
} from "@banda/contract/agents"
import { useMachineOf, useRun } from "@banda/core/react"
import { useAct } from "@banda/ui/hooks/use-act"
import { useInFront } from "@banda/ui/hooks/use-in-front"
import { READ_AGAIN, useLive } from "@banda/ui/hooks/use-live"
import {
  type ReactNode,
  useCallback,
  useEffect,
  useEffectEvent,
  useMemo,
  useRef,
  useState,
} from "react"
import { harnessName, harnessShort, useHarnesses } from "../harnesses"
import { ANSWER } from "../list/rows"
import type { Asked } from "../thread/asks"
import { useThreadAround } from "../thread/context"
import {
  AFTER_ANSWER,
  answerOf,
  answering,
  due,
  FRESH,
  type Reading,
  looks,
  quietOf,
  refusedAfter,
  rereads,
  shownOf,
} from "./away"
import { waitsFor } from "./asking"
import type { Values } from "./form"
import { StandsInChat, usePointsInChat } from "./InChat"
import { type Answer, Question, QuestionCard } from "./Questions"

/** What of the asking Task changes what is drawn, which the engine sorts
 * out: not each piece of a reply while that Task works. */
const CHANGES = [
  "question.answered",
  "question.closed",
  "thread.renamed",
  "thread.deleted",
]

const UNREACHED =
  "The Task of the Question pointed at here can't be reached now."

/** Its Question, pointed at by `entry`; where it cannot be read,
 * `elsewhere`, the message a window from before draws. */
export function Pointed({
  pointer,
  entry,
  elsewhere,
}: {
  pointer: Pointer
  entry: string
  elsewhere: ReactNode
}) {
  const { engine, host, project } = useThreadAround()
  // Read here where both are of one machine the Window knows; else by
  // this Task's engine, which reaches one the Window does not know too.
  const asker = useMachineOf(pointer.project, undefined)
  const mine = useMachineOf(project, host)
  if (asker && mine && asker.key === mine.key)
    return <PointedOn engine={engine} pointer={pointer} entry={entry} />
  return (
    <PointedAway
      engine={engine}
      project={project}
      entry={entry}
      asker={pointer.project}
      elsewhere={elsewhere}
    />
  )
}

/** A Question of another machine's Project, as `agents.pointed` reads it
 * there, which says its Task's title and its machine; answered by the
 * Window's `agents.answer`, which goes to that machine. */
function PointedAway({
  engine,
  project,
  entry,
  asker,
  elsewhere,
}: {
  engine: Engine
  project: ProjectId
  entry: string
  asker: ProjectId
  elsewhere: ReactNode
}) {
  const run = useRun()
  const [reading, setReading] = useState<Reading>({ state: "loading" })
  const [round, setRound] = useState(0)
  // The answers sent here, while the reads after the last are to come.
  const [sent, setSent] = useState<number | null>(null)
  // An answer chosen, sent as the read right after it settles, or after
  // FRESH, or as the card goes, whichever is first: the asking engine
  // judges it, and that read draws the card as it stands.
  const chosen = useRef<Chosen | null>(null)
  const [sending, setSending] = useState(false)
  const [seen, setSeen] = useState(false)
  const front = useInFront()
  const read = useRef(0)
  const again = useCallback(() => setRound((round) => round + 1), [])
  const send = useEffectEvent((fresh?: PointedView) => {
    const answer = chosen.current
    if (!answer) return
    chosen.current = null
    setSending(false)
    const view = fresh ?? answer.view
    run(ANSWER, answerOf(asker, view, answer.choice, answer.values))
    setSent((sent) => (sent ?? 0) + 1)
  })
  useEffect(() => {
    if (!sending) return
    const wait = setTimeout(send, FRESH)
    return () => {
      clearTimeout(wait)
      send()
    }
  }, [sending])
  // The one reader: as drawn, and again as `round` counts.
  useEffect(() => {
    let stopped = false
    read.current = Date.now()
    // A read begun before the answer was chosen does not send it.
    const settle = (fresh?: PointedView) => {
      const answer = chosen.current
      if (answer && answer.round <= round) send(fresh)
    }
    engine.call("agents.pointed", { entry }, { project }).then(
      (view) => {
        if (stopped) return
        setReading({ state: "ready", view })
        settle(view)
      },
      (error: unknown) => {
        if (stopped) return
        const blink =
          error instanceof Lost ||
          error instanceof Unreachable ||
          (error instanceof Refused && error.unsent)
        const code =
          error instanceof Refused && !blink ? error.refusal.code : "unreached"
        setReading((last) => refusedAfter(last, code, blink))
        settle()
      }
    )
    return () => {
      stopped = true
    }
  }, [engine, project, entry, round])
  // Again as it comes into sight and as the window comes to the front,
  // where `looks` says, unless it was read just now.
  const look = useEffectEvent(() => {
    if (front && looks(reading, seen) && Date.now() - read.current > FRESH)
      again()
  })
  useEffect(() => look(), [front, seen])
  // And by the clock while it waits in sight.
  const clock = useMemo(() => rereads(again), [again])
  const busy = sending || sent !== null
  const ticks = due(reading, seen && front, busy)
  useEffect(() => clock(ticks), [clock, ticks])
  useEffect(() => () => clock(false), [clock])
  useEffect(() => {
    if (sent === null) return
    // It waits for its answer until the last read: one that went
    // nowhere leaves it to be answered again.
    const last = AFTER_ANSWER.length - 1
    const timers = AFTER_ANSWER.map((after, at) =>
      setTimeout(() => {
        again()
        if (at === last) setSent(null)
      }, after)
    )
    return () => timers.forEach(clearTimeout)
  }, [sent, again])
  const shown = shownOf(reading)
  if (shown.kind === "none") return null
  if (shown.kind === "line") return elsewhere
  if (shown.kind === "quiet") return <Quiet why={shown.why} />
  const { view, task } = shown
  const onAnswer: Answer = (choice, values) => {
    chosen.current = { choice, values, view, round: round + 1 }
    setSending(true)
    again()
  }
  return (
    <PointedCard
      entry={entry}
      engine={engine}
      project={asker}
      question={view.question as Asked}
      title={task}
      harness={view.harness}
      answering={sending || answering(sent !== null, view)}
      onAnswer={onAnswer}
      onSeen={setSeen}
    />
  )
}

/** An answer its Person chose, and the read it waits for. */
type Chosen = {
  choice: string
  values?: Values
  view: PointedView
  round: number
}

function PointedOn({
  engine,
  pointer,
  entry,
}: {
  engine: Engine
  pointer: Pointer
  entry: string
}) {
  const { project, task, item } = pointer
  const source = useMemo(
    () => ({
      read: () =>
        engine.call("agents.task", { thread: task, entry: item }, { project }),
      filter: { module: "agents", subject: task, kinds: CHANGES },
      apply: () => READ_AGAIN,
    }),
    [engine, project, task, item]
  )
  const live = useLive(engine, project, source)
  const acting = useAct()
  if (live.state === "loading") return null
  const asked = live.state === "ready" ? live.view.items[0] : undefined
  if (live.state === "refused" || asked?.body.kind !== "question") {
    const code = live.state === "ready" ? "not_found" : live.refusal.code
    return <Quiet why={quietOf(code) ?? UNREACHED} />
  }
  const { harness } = live.view.task
  const title = live.view.task.title || "New Task"
  const question = asked as Asked
  const onAnswer: Answer = (choice, values) =>
    void acting.act(
      () =>
        engine.command(
          "agents.answer",
          { item, choice, ...(values && { values }) },
          project
        ),
      "your answer"
    )
  return (
    <div className="flex flex-col gap-1">
      <PointedCard
        entry={entry}
        engine={engine}
        project={project}
        question={question}
        title={title}
        harness={harness}
        answering={acting.busy}
        onAnswer={onAnswer}
      />
      {acting.problem && (
        <p className="text-meta text-destructive">{acting.problem}</p>
      )}
    </div>
  )
}

/** A Question pointed at by `entry`, drawn as its Task's chat draws it,
 * its Task's name first; while it waits, one its Thread counts. */
function PointedCard({
  entry,
  engine,
  project,
  question,
  title,
  harness,
  answering,
  onAnswer,
  onSeen,
}: {
  entry: string
  engine: Engine
  project: ProjectId
  question: Asked
  title: string
  harness: string
  answering: boolean
  onAnswer: Answer
  /** Told as it comes into sight and leaves it, where its Thread says. */
  onSeen?: (sees: boolean) => void
}) {
  const harnesses = useHarnesses(engine)
  const points = usePointsInChat()
  const says = points?.says
  const waits = question.body.state === "open"
  const words = waitsFor(question.body)
  const { id, at } = question
  useEffect(() => {
    if (!says || !waits) return
    says(entry, { question: `${project}/${id}`, who: title, words, at })
    return () => says(entry, undefined)
  }, [says, waits, entry, project, id, title, words, at])
  const keyed = points?.keyed === entry
  const card = (
    <QuestionCard
      engine={engine}
      project={project}
      item={question}
      asker={title}
      name={harnessName(harnesses, harness)}
      answering={answering}
      onAnswer={onAnswer}
      inChat
      keys={keyed ? points.keys : undefined}
      keyed={keyed}
    />
  )
  return (
    <Question
      question={question.body}
      askedAt={question.at}
      agent={harnessShort(harnesses, harness)}
      task={title}
      card={
        points && waits ? (
          <StandsInChat id={entry} stands={points.stands} onSeen={onSeen}>
            {card}
          </StandsInChat>
        ) : (
          card
        )
      }
    />
  )
}

function Quiet({ why }: { why: string }) {
  return <p className="text-ui text-muted-foreground">{why}</p>
}
