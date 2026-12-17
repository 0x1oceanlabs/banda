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
 */
import { Refused, type Engine, type ProjectId } from "@banda/contract"
import { type Pointer } from "@banda/contract/agents"
import { usePlaced, useRun } from "@banda/core/react"
import { useAct } from "@banda/ui/hooks/use-act"
import { READ_AGAIN, useLive } from "@banda/ui/hooks/use-live"
import { type ReactNode, useEffect, useMemo, useState } from "react"
import { harnessName, harnessShort, useHarnesses } from "../harnesses"
import { ANSWER } from "../list/rows"
import type { Asked } from "../thread/asks"
import { useThreadAround } from "../thread/context"
import {
  AFTER_ANSWER,
  answerOf,
  answering,
  type Reading,
  shownOf,
} from "./pointed"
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
  const placed = usePlaced(pointer.project, undefined)
  if (placed.host === host)
    return <PointedOn engine={engine} pointer={pointer} />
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
  const harnesses = useHarnesses(engine)
  const [reading, setReading] = useState<Reading>({ state: "loading" })
  const [round, setRound] = useState(0)
  const [answered, setAnswered] = useState(0)
  const [waiting, setWaiting] = useState(false)
  // Read as drawn, and again as `round` counts.
  useEffect(() => {
    let stopped = false
    engine.call("agents.pointed", { entry }, { project }).then(
      (view) => !stopped && setReading({ state: "ready", view }),
      (error: unknown) =>
        !stopped &&
        setReading({
          state: "refused",
          code: error instanceof Refused ? error.refusal.code : "unreached",
        })
    )
    return () => {
      stopped = true
    }
  }, [engine, project, entry, round])
  useEffect(() => {
    if (!answered) return
    // It waits for its answer until the last read: one that went
    // nowhere leaves it to be answered again.
    const last = AFTER_ANSWER.length - 1
    const timers = AFTER_ANSWER.map((after, at) =>
      setTimeout(() => {
        setRound((round) => round + 1)
        if (at === last) setWaiting(false)
      }, after)
    )
    return () => timers.forEach(clearTimeout)
  }, [answered])
  const shown = shownOf(reading)
  if (shown.kind === "line") return elsewhere
  if (shown.kind === "quiet") return <Quiet why={shown.why} />
  const { view, task } = shown
  const asked = view.question as Asked
  // What was decided before on its page is read on its machine, which
  // this Pane reaches only through its own engine: not here.
  const card = { ...asked, body: { ...asked.body, on: undefined } }
  const onAnswer: Answer = (choice, values) => {
    run(ANSWER, answerOf(asker, view, choice, values))
    setWaiting(true)
    setAnswered((count) => count + 1)
  }
  return (
    <Question
      question={asked.body}
      askedAt={asked.at}
      agent={harnessShort(harnesses, view.harness)}
      task={task}
      card={
        <QuestionCard
          engine={engine}
          project={asker}
          item={card}
          asker={task}
          name={harnessName(harnesses, view.harness)}
          answering={answering(waiting, view)}
          onAnswer={onAnswer}
          inChat
          keyed={false}
        />
      }
    />
  )
}

function PointedOn({ engine, pointer }: { engine: Engine; pointer: Pointer }) {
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
  const harnesses = useHarnesses(engine)
  const acting = useAct()
  if (live.state === "loading") return null
  const asked = live.state === "ready" ? live.view.items[0] : undefined
  if (live.state === "refused" || asked?.body.kind !== "question") {
    const why =
      live.state === "ready" || live.refusal.code === "not_found"
        ? "The Question pointed at here is gone."
        : live.refusal.code === "forbidden"
          ? "The Question pointed at here is out of your reach."
          : UNREACHED
    return <Quiet why={why} />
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
      <Question
        question={question.body}
        askedAt={question.at}
        agent={harnessShort(harnesses, harness)}
        task={title}
        card={
          <QuestionCard
            engine={engine}
            project={project}
            item={question}
            asker={title}
            name={harnessName(harnesses, harness)}
            answering={acting.busy}
            onAnswer={onAnswer}
            inChat
            keyed={false}
          />
        }
      />
      {acting.problem && (
        <p className="text-meta text-destructive">{acting.problem}</p>
      )}
    </div>
  )
}

function Quiet({ why }: { why: string }) {
  return <p className="text-ui text-muted-foreground">{why}</p>
}
