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
 * (#4099). Its machine says when it is answered or closed there, which
 * its Thread hears as `pointed.moved` (#4096): it reads again then. The
 * clock stays, for a machine from before.
 */
import { type Engine, type ProjectId } from "@banda/contract"
import { type Pointer } from "@banda/contract/agents"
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
  readingAfter,
  rereads,
  shownOf,
} from "./away"
import { waitsFor } from "./asking"
import { StandsInChat, usePointsInChat } from "./InChat"
import { questionOf } from "./in-view"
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
 * `elsewhere`, the message a window from before draws. `moved` says when
 * another machine last said its Question moved (#4096). */
export function Pointed({
  pointer,
  entry,
  elsewhere,
  moved,
}: {
  pointer: Pointer
  entry: string
  elsewhere: ReactNode
  moved?: number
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
      moved={moved}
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
  moved,
}: {
  engine: Engine
  project: ProjectId
  entry: string
  asker: ProjectId
  elsewhere: ReactNode
  moved?: number
}) {
  const run = useRun()
  const [reading, setReading] = useState<Reading>({ state: "loading" })
  const [round, setRound] = useState(0)
  // The answers sent here, while the reads after the last are to come.
  const [sent, setSent] = useState<number | null>(null)
  const [seen, setSeen] = useState(false)
  const front = useInFront()
  // When the last read settled.
  const read = useRef(0)
  const again = useCallback(() => setRound((round) => round + 1), [])
  // The one reader: as drawn, and again as `round` counts.
  useEffect(() => {
    let stopped = false
    engine.call("agents.pointed", { entry }, { project }).then(
      (view) => {
        if (stopped) return
        read.current = Date.now()
        setReading({ state: "ready", view })
      },
      (error: unknown) => {
        if (stopped) return
        read.current = Date.now()
        setReading((last) => readingAfter(last, error))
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
  // And as its machine says it moved (#4096), after it was drawn: a move
  // from before is in the read it was drawn with.
  const heard = useRef(moved)
  useEffect(() => {
    if (moved === heard.current) return
    heard.current = moved
    again()
  }, [moved, again])
  // And by the clock while it waits in sight.
  const ticks = due(reading, seen && front, sent !== null)
  useEffect(() => rereads(again, ticks), [again, ticks])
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
  // Sent at once, and read again with it: the asking engine judges it,
  // and refuses one to a Question answered, closed or gone in its words.
  const onAnswer: Answer = (choice, values) => {
    run(ANSWER, answerOf(asker, view, choice, values))
    setSent((sent) => (sent ?? 0) + 1)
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
      answering={answering(sent !== null, view)}
      onAnswer={onAnswer}
      onSeen={setSeen}
    />
  )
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
  const [sent, setSent] = useState<{ question: Asked; round: number }>()
  const live = useLive(engine, project, source, sent?.round)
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
  const onAnswer: Answer = async (choice, values) => {
    await acting.act(
      () =>
        engine.command(
          "agents.answer",
          { item, choice, ...(values && { values }) },
          project
        ),
      "your answer"
    )
    // The command can finish before the card hears the fact. Even a
    // refusal can mean it was answered elsewhere. Read the actual choice
    // from the asking Task, never send the answer again to find out.
    setSent({ question, round: (sent?.round ?? 0) + 1 })
  }
  // Keep Submit disabled and any refusal private until the next snapshot.
  const answering = acting.busy || sent?.question === question
  return (
    <div className="flex flex-col gap-1">
      <PointedCard
        entry={entry}
        engine={engine}
        project={project}
        question={question}
        title={title}
        harness={harness}
        answering={answering}
        onAnswer={onAnswer}
      />
      {!answering && question.body.state === "open" && acting.problem && (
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
    says(entry, { question: questionOf(project, id), who: title, words, at })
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
      keys={keyed ? points.keys : undefined}
      escStops={points?.escStops}
    />
  )
  return (
    <Question
      question={question.body}
      item={question.id}
      pointer={entry}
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
