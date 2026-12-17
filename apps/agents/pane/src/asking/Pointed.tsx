/**
 * Another Task's Question where an Agent pointed at it in its own reply
 * (#3493; ADR 0191, decision 4): read in its own Task by its ids, never a
 * copy, and drawn as that Task's chat draws it, with the Task's name
 * first. While it waits, its card, answered here by the one door,
 * `agents.answer` in its Project; then its line; a quiet line where its
 * Task is gone or out of reach. One of a Project on another machine
 * than this Task's is not read here yet: its line, and its Task to open
 * there, through the window's router (`openFrom`).
 */
import { usePlaced } from "@banda/core/react"
import type { Engine } from "@banda/contract"
import { type Pointer } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { useAct } from "@banda/ui/hooks/use-act"
import { READ_AGAIN, useLive } from "@banda/ui/hooks/use-live"
import { useMemo } from "react"
import { harnessName, harnessShort, useHarnesses } from "../harnesses"
import type { Asked } from "../thread/asks"
import { useThreadAround } from "../thread/context"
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

/** Its Question where it is on this Task's machine; on another, `text`,
 * the line a window from before says too, and its Task to open. */
export function Pointed({ pointer, text }: { pointer: Pointer; text: string }) {
  const { engine, host, acts } = useThreadAround()
  const placed = usePlaced(pointer.project, undefined)
  if (placed.host !== host) {
    const { project, task: thread } = pointer
    const open = () =>
      acts.openFrom({ project, thread, project_name: "", title: "" })
    return (
      <div className="flex flex-col items-start gap-1">
        <p className="text-ui">{text}</p>
        <Button size="sm" variant="outline" onClick={open}>
          Open its Task
        </Button>
      </div>
    )
  }
  return <PointedOn engine={engine} pointer={pointer} />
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
