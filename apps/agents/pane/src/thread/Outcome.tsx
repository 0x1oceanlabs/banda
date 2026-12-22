/** A side chat's outcome (ADR 0209). Only the live card in this window
 * can take it. Capture the destination before asking and check it again
 * when that exact turn ends. Nothing here can submit a Question. */
import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import type { Engine, ProjectId } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import { toast } from "@banda/ui/components/sonner"
import { useRead } from "@banda/ui/hooks/use-read"
import { problem } from "@banda/ui/lib/words"
import { ArrowLeftIcon } from "lucide-react"
import { draftIn } from "./ask-about"
import { isOpenAsk } from "./asks"
import { isReply, type ThreadState, working } from "./state"

type Destination = { task: string; question?: string }
// Like its draft, a Thread keeps its ID when it moves. A Question
// cannot move while open. Scope the destination to the current Project.
const targets = new Map<string, { project: string; to: Destination }>()
const listeners = new Set<() => void>()
function tell() {
  for (const listener of listeners) listener()
}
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
  tell()
}

/** A new message in an old tab must not keep referring to a Question
 * the Task has answered, closed or rewound away. Check a tab that opens
 * after the Question closed too. A page not yet read says nothing. */
export function followDiscussions(
  project: string,
  task: string,
  { items, earlier }: Pick<ThreadState, "items" | "earlier">
) {
  const forgetClosed = () => {
    let changed = false
    for (const [id, { project: at, to: target }] of targets) {
      if (at !== project || target.task !== task || !target.question) continue
      const item = items.findLast((one) => one.id === target.question)
      if (item ? isOpenAsk(item) : earlier !== undefined) continue
      // Discard the destination. Never redirect a pending draft to the Task.
      targets.delete(id)
      changed = true
    }
    if (changed) tell()
  }
  forgetClosed()
  return subscribe(forgetClosed)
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

type Writer = { field: number; append: (text: string) => void }
const cards = new Map<string, Writer>()

export type Discussion = {
  project: string
  task: string
  question: string
}
export function useAnswerDraft(
  discussion: Discussion | undefined,
  writer: Writer | undefined
) {
  const id =
    discussion && key(discussion.project, discussion.task, discussion.question)
  // Each page gets its own writer. Changing fields or closing the
  // Question invalidates a request still in flight.
  useLayoutEffect(() => {
    if (!id || !writer) return
    cards.set(id, writer)
    tell()
    return () => {
      if (cards.get(id) !== writer) return
      cards.delete(id)
      tell()
    }
  }, [id, writer])
}

type Request = {
  target: Destination
  turn?: string
  at?: number | null
  writer?: Writer
}

export function Outcome({
  engine,
  project,
  thread,
  state,
  afterDraft,
}: {
  engine: Engine
  project: ProjectId
  thread: string
  state: ThreadState
  /** Reveal the Task only after the draft has been delivered. */
  afterDraft?: () => void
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
  const writer = useSyncExternalStore(subscribe, () =>
    target?.question
      ? cards.get(key(project, target.task, target.question))
      : undefined
  )
  const [request, setRequest] = useState<Request>()
  const turn =
    request?.turn && state.turns.find((one) => one.id === request.turn)
  // Editing a queued request makes it an ordinary message. Its reply
  // needs neither a check of the card nor a place in the draft.
  const asked =
    turn && turn.state === "done"
      ? state.items.findLast((item) => item.id === turn.message)?.body
      : undefined
  const drafted = asked?.kind === "message" && !!asked.draft
  // Another window can answer before this one hears the event. Read
  // the Task's row once per completed draft, even for the same card.
  const check = useMemo(() => {
    if (!drafted || !target?.question || request?.target !== target) return null
    const { task, question } = target
    return () =>
      engine.call("agents.tasks", { task }, { project, once: true }).then(
        ({ tasks }) =>
          tasks.some(
            (row) =>
              row.id === task && row.asking.some((ask) => ask.item === question)
          ),
        // A failed read says nothing about whether the card closed.
        () => undefined
      )
  }, [drafted, engine, project, request, target])
  const waiting = useRead(check)
  const open = waiting.state === "ready" ? waiting.value : undefined
  // The receipt can arrive before the turn, or after a rewind already
  // removed it. Only wait until the chat catches up to the receipt.
  const pending =
    !!request &&
    (!turn
      ? request.at == null || state.at < request.at
      : turn.state === "running" ||
        turn.state === "queued" ||
        (check !== null && waiting.state === "loading"))
  const delivered = useRef<string>(undefined)
  useEffect(() => {
    if (!request?.turn || pending || delivered.current === request.turn) return
    delivered.current = request.turn
    setRequest(undefined)
    if (
      !turn ||
      target !== request.target ||
      target.task !== state.sideOf ||
      target !== destinationOf(project, thread)
    )
      return
    if (turn.state === "done" && !drafted) return
    const reply = state.items
      .filter((item) => item.turn === turn.id)
      .findLast(isReply)
    const text = reply?.body.text.trim()
    if (turn.state !== "done" || !text) {
      toast.error("The side chat returned no draft")
      return
    }
    if (!target.question) draftIn(project, target.task, text)
    // Check again after layout. The card can change pages in the same
    // render as the turn ends.
    else if (
      open &&
      request.writer &&
      cards.get(key(project, target.task, target.question)) === request.writer
    )
      request.writer.append(text)
    else {
      // The answer event may never reach this window. Later messages
      // must not carry a reference the engine already told us is stale.
      if (open === false) {
        targets.delete(thread)
        tell()
      }
      toast("Couldn’t add the draft to your answer. It’s in Side chat.")
      return
    }
    afterDraft?.()
  }, [
    request,
    turn,
    pending,
    state,
    project,
    thread,
    target,
    afterDraft,
    open,
    drafted,
  ])

  if (
    !target ||
    target.task !== state.sideOf ||
    (target.question && !writer) ||
    !state.items.some(isReply)
  )
    return null
  const ask = async () => {
    setRequest({ target, writer })
    try {
      const { answer, at } = await engine.commandAt(
        "agents.send",
        target.question && writer
          ? {
              thread,
              discusses: target.question,
              draft: { kind: "answer", field: writer.field },
            }
          : { thread, draft: { kind: "message" } },
        project
      )
      if (!answer.turn) throw new Error("No draft started")
      setRequest({ target, writer, turn: answer.turn, at })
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
