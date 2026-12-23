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
import type { Engine, Event, ProjectId } from "@banda/contract"
import { decodeFact } from "@banda/contract/agents"
import type { Wait } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import { toast } from "@banda/ui/components/sonner"
import { useRead } from "@banda/ui/hooks/use-read"
import { problem } from "@banda/ui/lib/words"
import { ArrowLeftIcon, CheckIcon } from "lucide-react"
import { topicOf } from "../asking/asking"
import { draftIn } from "./ask-about"
import { type Asked, isOpenAsk } from "./asks"
import { isReply, type ThreadState, working } from "./state"

type Destination = { task: string; question?: string }
// Like its draft, a Thread keeps its ID when it moves. A Question
// cannot move while open. Scope the destination to the current Project.
type Target = { project: string; to: Destination; proposed?: string }
const targets = new Map<string, Target>()
// A reply to a message sent for this card enables a draft. The last
// visible reply could belong to another card, even after a rewind.
const exchanges = new WeakMap<Destination, ReadonlySet<string>>()
const deferred = new WeakMap<
  Destination,
  { after: number; commands: Set<string> }
>()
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

export function discussionTurns(target: Destination | undefined) {
  return target && exchanges.get(target)
}

/** Match by the receipt of Send, never by the order replies arrived in. */
export function discussed(
  project: string,
  side: string,
  question: string | undefined,
  turn: string | undefined
) {
  const to = destinationOf(project, side)
  if (!question || !turn || to?.question !== question) return
  exchanges.set(to, new Set(exchanges.get(to)).add(turn))
  tell()
}

/** A native box lives outside the page. A pending switch keeps the
 * old destination and prevents that box sending under the dialog. */
export function switching(project: string, side: string) {
  const current = targets.get(side)
  return current?.project === project && !!current.proposed
}

/** A reused tab can be asked about a different Question. */
export function openedSide(
  project: string,
  side: string,
  task: string,
  question?: string,
  unsent = false
) {
  const previous = destinationOf(project, side)
  const current = previous?.task === task ? previous : undefined
  if (current && current.question === question) {
    if (!targets.get(side)?.proposed) return
    targets.set(side, { project, to: current })
  } else if (question && unsent) {
    // Keep the old address until the Person agrees to take their words along.
    targets.set(side, { project, to: current ?? { task }, proposed: question })
  } else {
    targets.set(side, { project, to: { task, question } })
  }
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
    const closed = (question: string) => {
      const item = items.findLast((one) => one.id === question)
      return item ? !isOpenAsk(item) : earlier === undefined
    }
    for (const [id, { project: at, to: target, proposed }] of targets) {
      if (at !== project || target.task !== task) continue
      const drop = proposed && closed(proposed)
      if (target.question && closed(target.question)) {
        // A switch can outlive the original card. Keep asking about the
        // new one, but discard the address of any draft already in flight.
        if (proposed && !drop)
          targets.set(id, { project, to: { task }, proposed })
        else targets.delete(id)
        changed = true
      } else if (drop) {
        targets.set(id, { project, to: target })
        changed = true
      }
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

/** The queue can send from another window while this tab is closed.
 * Remember where to start reading for the first outstanding receipt. */
export function queuedDiscussion(
  target: Destination,
  command: string,
  after: number
) {
  const pending = deferred.get(target)
  if (pending) pending.commands.add(command)
  else {
    deferred.set(target, { after, commands: new Set([command]) })
    tell()
  }
}

function takeCommand(project: string, side: string, command: string) {
  const target = destinationOf(project, side)
  if (!target) return
  const pending = deferred.get(target)
  if (!pending?.commands.delete(command)) return
  if (pending.commands.size === 0) deferred.delete(target)
  return target
}

export function returnedDiscussion(wait: Wait) {
  if (takeCommand(wait.project, wait.item, wait.call.command)) tell()
}

/** When the machine comes back the Thread hears the same command ID
 * on the posted message. Its turn is the receipt for Send when back. */
export function postedDiscussion(project: string, event: Event) {
  const command = event.source?.command
  const side = event.subject
  if (!command || !side) return
  const fact = decodeFact(event)
  if (fact?.kind !== "message.posted") return
  const target = takeCommand(project, side, command)
  if (target) discussed(project, side, target.question, fact.payload.turn)
}

type Writer = { field: number; append: (text: string, reply: string) => void }
const cards = new Map<string, { writer: Writer; added?: string }>()
export type Source = ReturnType<typeof topicOf> & {
  id: string
  who?: string
  go: () => void
}
const sources = new Map<string, Source>()

export type Discussion = {
  project: string
  task: string
  question: string
}
function useLive<Value>(
  live: Map<string, Value>,
  discussion: Discussion | undefined,
  value: Value | undefined
) {
  const id =
    discussion && key(discussion.project, discussion.task, discussion.question)
  useLayoutEffect(() => {
    if (!id || !value) return
    live.set(id, value)
    tell()
    return () => {
      if (live.get(id) !== value) return
      live.delete(id)
      tell()
    }
  }, [id, live, value])
}

/** Changing fields invalidates a draft in flight, without changing
 * the card the discussion points to. A permission has no writer. */
export function useAnswerDraft(
  discussion: Discussion | undefined,
  writer: Writer | undefined,
  added?: string
) {
  const card = useMemo(() => writer && { writer, added }, [writer, added])
  useLive(cards, discussion, card)
}

export function useQuestionSource(
  discussion: Discussion | undefined,
  item: Asked,
  {
    who,
    words,
    detail,
    onGo,
  }: {
    who?: string
    words: string
    detail?: string
    onGo?: (id: string) => void
  }
) {
  const task = discussion?.task
  const go = useRef(onGo)
  useLayoutEffect(() => {
    go.current = onGo
  }, [onGo])
  const source = useMemo(
    () =>
      task
        ? {
            ...topicOf(item.body, words, detail),
            id: item.id,
            who,
            go: () => go.current?.(item.id),
          }
        : undefined,
    [task, item, who, words, detail]
  )
  useLive(sources, discussion, source)
}

const idle = () => () => {}

/** Read the same address as Send. A tab moved to another Project or
 * separated from its original Task can never point back to that card. */
export function useSource(project: string, side: string | null, task?: string) {
  const listen = side && task ? subscribe : idle
  const current = () => {
    const target = side && targets.get(side)
    return target && target.project === project && target.to.task === task
      ? target
      : undefined
  }
  const target = useSyncExternalStore(listen, current)
  const source = (question?: string) =>
    task && question ? sources.get(key(project, task, question)) : undefined
  const card = useSyncExternalStore(listen, () => source(target?.to.question))
  const proposed = useSyncExternalStore(listen, () => source(target?.proposed))
  const choose = (change: boolean) => {
    if (!task || !side || !target || current() !== target) return
    if (change && (!proposed || source(target.proposed) !== proposed)) return
    openedSide(
      project,
      side,
      task,
      change ? target.proposed : target.to.question
    )
  }
  return { card, proposed, choose, pending: !!target?.proposed }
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
  const card = useSyncExternalStore(subscribe, () =>
    target?.question
      ? cards.get(key(project, target.task, target.question))
      : undefined
  )
  const writer = card?.writer
  const turns = useSyncExternalStore(subscribe, () => discussionTurns(target))
  const after = useSyncExternalStore(
    subscribe,
    () => target && deferred.get(target)?.after
  )
  // The Thread's ordinary subscription starts after the latest snapshot.
  // A queued message may already be in it. Replay just its posted facts
  // until the commands have landed or come back.
  useEffect(() => {
    if (after === undefined || !target || target.task !== state.sideOf) return
    return engine.follow(
      project,
      after,
      { module: "agents", subject: thread, kinds: ["message.posted"] },
      (event) => postedDiscussion(project, event),
      () => {}
    )
  }, [engine, project, thread, target, state.sideOf, after])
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
    if (turn.state !== "done" || !reply || !text) {
      toast.error("The side chat returned no draft")
      return
    }
    if (!target.question) draftIn(project, target.task, text)
    // Check again after layout. The card can change pages in the same
    // render as the turn ends.
    else if (
      open &&
      request.writer &&
      cards.get(key(project, target.task, target.question))?.writer ===
        request.writer
    )
      request.writer.append(text, reply.id)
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

  if (!target || target.task !== state.sideOf) return null
  if (
    target.question &&
    (!writer ||
      !turns ||
      !state.items.findLast(
        (item) => item.turn && turns.has(item.turn) && isReply(item)
      ))
  )
    return null
  const latest = state.items.findLast(isReply)
  if (!latest) return null
  if (card?.added === latest.id)
    return (
      <div
        role="status"
        className="flex items-center gap-1.5 text-meta text-muted-foreground"
      >
        <CheckIcon className="size-3.5" />
        Added to answer
      </div>
    )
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
