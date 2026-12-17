/**
 * Another Task's Question where an Agent pointed at it in its own reply
 * (#3493; ADR 0191, decision 4): read in its own Task by its ids, never a
 * copy, and drawn as that Task's chat draws it, with the Task's name
 * first. While it waits, its card, answered here by the one door,
 * `agents.answer` in its Project; then its line; a quiet line where its
 * Task is gone or out of reach.
 */
import { type Event, Refused } from "@banda/contract"
import {
  decodeFact,
  type ItemId,
  type Pointer,
  type ThreadView,
} from "@banda/contract/agents"
import { READ_AGAIN, useLive } from "@banda/ui/hooks/use-live"
import { useMemo, useState } from "react"
import { harnessName, harnessShort, useHarnesses } from "../harnesses"
import type { Asked } from "../thread/asks"
import { useThreadAround } from "../thread/context"
import { namedBy } from "../thread/facts"
import { type Answer, Question, QuestionCard } from "./Questions"

export function Pointed({ pointer }: { pointer: Pointer }) {
  const { engine } = useThreadAround()
  const { project, task, item } = pointer
  const source = useMemo(
    () => ({
      read: () =>
        engine.call("agents.task", { thread: task, entry: item }, { project }),
      filter: { module: "agents", subject: task },
      apply: (view: ThreadView, event: Event) =>
        changes(event, item) ? READ_AGAIN : view,
    }),
    [engine, project, task, item]
  )
  const live = useLive(engine, project, source)
  const harnesses = useHarnesses(engine)
  const [answering, setAnswering] = useState(false)
  const [failed, setFailed] = useState<string>()
  if (live.state === "loading") return null
  const asked = live.state === "ready" ? live.view.items[0] : undefined
  if (live.state === "refused" || asked?.body.kind !== "question") {
    const why =
      live.state === "ready" || live.refusal.code === "not_found"
        ? "The Question pointed at here is gone."
        : live.refusal.code === "forbidden"
          ? "The Question pointed at here is out of your reach."
          : "The Task of the Question pointed at here can't be reached now."
    return <p className="text-ui text-muted-foreground">{why}</p>
  }
  const { harness } = live.view.task
  // As the engine names one with no title yet.
  const title = live.view.task.title || "A Task"
  const name = harnessName(harnesses, harness)
  const question = asked as Asked
  const onAnswer: Answer = (choice, values) => {
    setAnswering(true)
    setFailed(undefined)
    engine
      .command(
        "agents.answer",
        { item, choice, ...(values && { values }) },
        project
      )
      .catch((error: unknown) =>
        setFailed(
          error instanceof Refused ? error.refusal.message : String(error)
        )
      )
      .finally(() => setAnswering(false))
  }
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
            name={name}
            answering={answering}
            onAnswer={onAnswer}
            inChat
            keyed={false}
          />
        }
      />
      {failed && <p className="text-meta text-destructive">{failed}</p>}
    </div>
  )
}

/** Whether `event` of the asking Task changes what is drawn: a fact of
 * the Question, or of the Task's name or its end. */
function changes(event: Event, item: ItemId): boolean {
  const fact = decodeFact(event)
  if (!fact) return false
  return (
    namedBy(fact) === item ||
    fact.kind === "thread.renamed" ||
    fact.kind === "thread.deleted"
  )
}
