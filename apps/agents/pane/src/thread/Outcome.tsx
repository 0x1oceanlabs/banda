/** A side chat's outcome (ADR 0209). Only the live card in this window
 * can take it. Capture the destination before asking and check it again
 * when that exact turn ends. Nothing here can submit a Question. */
import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Run } from "@banda/core/react"
import { paneOf } from "@banda/ui/pane"
import { Button } from "@banda/ui/components/button"
import { toast } from "@banda/ui/components/sonner"
import { problem } from "@banda/ui/lib/words"
import { ArrowLeftIcon } from "lucide-react"
import { threadPane } from "../ThreadPane"
import { draftIn } from "./ask-about"
import { threadArgs } from "./session"
import { isReply, type ThreadState, working } from "./state"

type Destination = { task: string; question?: string }
// Like its draft, a Thread keeps its ID when it moves. A Question
// cannot move while open. Scope the destination to the current Project.
const targets = new Map<string, { project: string; to: Destination }>()
const listeners = new Set<() => void>()
function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}
const key = (...parts: string[]) => parts.join("\n")

export function destinationOf(project: string, side: string) {
  const current = targets.get(side)
  return current?.project === project ? current.to : undefined
}

/** A reused tab can be asked about a different Question. */
export function openedSide(
  project: string,
  side: string,
  task: string,
  question?: string
) {
  const current = destinationOf(project, side)
  if (current?.task === task && current.question === question) return
  targets.set(side, { project, to: { task, question } })
  for (const listener of listeners) listener()
}

/** Capture the selected card at Send. A later change of tab or Question
 * must not redirect a message already on its way. */
export function discussing(
  project: string,
  side: string | null,
  task?: string
) {
  const target = side && destinationOf(project, side)
  return target && target.task === task && target.question
    ? { discusses: target.question }
    : {}
}

type Writer = (text: string) => void
const cards = new Map<string, React.RefObject<Writer | null>>()

export type Discussion = {
  project: string
  task: string
  question: string
}
export function useAnswerDraft(
  discussion: Discussion | undefined,
  append?: (text: string) => void
) {
  const id =
    discussion && key(discussion.project, discussion.task, discussion.question)
  const writer = useRef<Writer | null>(null)
  useLayoutEffect(() => {
    writer.current = discussion && append ? append : null
  })
  useLayoutEffect(() => {
    if (!id) return
    cards.set(id, writer)
    return () => {
      if (cards.get(id) === writer) cards.delete(id)
    }
  }, [id])
}

type Request = {
  target: Destination
  turn?: string
  writer?: React.RefObject<Writer | null>
}

export function Outcome({
  engine,
  project,
  thread,
  pick,
  state,
}: {
  engine: Engine
  project: ProjectId
  thread: string
  /** Only while this tab is in front and the Task does not fit beside it. */
  pick?: Run
  state: ThreadState
}) {
  // A tab restored or carried to another Project did not open by the
  // action. Its own live Thread identifies the Task it can write to.
  useLayoutEffect(() => {
    if (state.sideOf && !destinationOf(project, thread))
      openedSide(project, thread, state.sideOf)
  }, [project, thread, state.sideOf])
  const target = useSyncExternalStore(subscribe, () =>
    destinationOf(project, thread)
  )
  const [request, setRequest] = useState<Request>()
  const turn =
    request?.turn && state.turns.find((one) => one.id === request.turn)
  const pending =
    !!request && (!turn || turn.state === "running" || turn.state === "queued")
  const delivered = useRef<string>(undefined)
  useEffect(() => {
    if (!request || !turn || pending || delivered.current === turn.id) return
    delivered.current = turn.id
    // A later rewind can remove this turn. It has already settled.
    setRequest(undefined)
    if (target !== request.target || target.task !== state.sideOf) return
    const reply = state.items
      .filter((item) => item.turn === turn.id)
      .findLast(isReply)
    const text = reply?.body.text.trim()
    if (turn.state !== "done" || !text) {
      toast.error("The side chat returned no draft")
      return
    }
    if (!target.question) draftIn(project, target.task, text)
    else if (
      request.writer?.current &&
      cards.get(key(project, target.task, target.question)) === request.writer
    )
      request.writer.current(text)
    else {
      toast("The question is no longer open. The draft is in Side chat.")
      return
    }
    // Only the Person still looking at this tab needs the Task revealed.
    // Leave the discussion open so they can come back to it.
    pick?.("pane.pick", {
      project,
      pane: paneOf(threadPane, threadArgs({ thread: target.task })),
    })
  }, [request, turn, pending, state, project, target, pick])

  if (!target || target.task !== state.sideOf || !state.items.some(isReply))
    return null
  const ask = async () => {
    const writer = target.question
      ? cards.get(key(project, target.task, target.question))
      : undefined
    if (target.question && !writer?.current) {
      toast("Open the question and choose Talk it over again")
      return
    }
    const purpose = target.question
      ? "my answer to the quoted question"
      : "my next message to the main Task"
    const text =
      "From our discussion, draft " +
      purpose +
      ". Return only one short sentence in my language. Do not use tools, act, or send anything."
    setRequest({ target, writer })
    try {
      const sent = await engine.command(
        "agents.send",
        { thread, text, ...discussing(project, thread, state.sideOf) },
        project
      )
      if (!sent.turn) throw new Error("No draft started")
      setRequest({ target, writer, turn: sent.turn })
    } catch (error) {
      setRequest(undefined)
      toast.error(problem(error, "Draft"))
    }
  }
  return (
    <div className="flex">
      <Button
        size="sm"
        variant="outline"
        disabled={pending || !!working(state)}
        onClick={() => void ask()}
      >
        <ArrowLeftIcon />
        {pending && request?.target === target
          ? "Drafting…"
          : target.question
            ? "Put in my answer"
            : "Put in my message"}
      </Button>
    </div>
  )
}
