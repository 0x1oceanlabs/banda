/**
 * What the Banda menu looks into of a Task that asks (ADR 0233, decisions
 * 3 and 4): its first Question, read in its own Task, and answered there by
 * the one door, `agents.answer`. No ready answer is chosen till the Person
 * moves to it or presses its number, so an Enter too many sends nothing.
 */
import type { ProjectId } from "@banda/contract"
import type { Item } from "@banda/contract/agents"
import { KeyCaps } from "@banda/ui/components/kbd"
import type {
  Did,
  FindProps,
  Led,
  MenuAct,
  MenuRow,
  Over,
} from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import { useRead } from "@banda/ui/hooks/use-read"
import { placeIn } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import { mayChange } from "@banda/ui/status"
import {
  ArrowRightIcon,
  MessageCircleQuestionIcon,
  PencilIcon,
} from "lucide-react"
import { useCallback, useLayoutEffect, useMemo } from "react"
import {
  aboutOf,
  allowsWords,
  answeredOf,
  holdsOf,
  leadOf,
} from "../asking/asking"
import { useQuestion } from "../asking/live"
import { type Ready, readsOf, readyOf, type Reply } from "../asking/ready"
import { byApp, byOther, type QuestionBody } from "../thread/asks"
import { useLate } from "../use-late"
import { showTask } from "./answering"

/** The Question `item` asks, for the menu to look into; none for a Task
 * that asks nothing, whose machine is away, or that its Person only reads. */
export function asksIn(item: Listed, project: ProjectId): Led | undefined {
  const [first] = item.mark === "asking" ? (item.asks ?? []) : []
  if (!first || item.away || !mayChange(item)) return undefined
  const at = {
    task: item.id,
    // What a side chat asks is in no page of its Task's.
    thread: first.side ?? item.id,
    item: first.by,
    who: item.by ?? "the Agent",
    ...(first.asker && { asker: first.asker }),
  }
  return {
    title: "Answer",
    icon: <MessageCircleQuestionIcon />,
    inside: {
      id: `agents.asked.${first.by}`,
      label: item.title,
      numbered: true,
      on: project,
      Find: (props) => <Asked {...props} {...at} />,
    },
  }
}

type At = { project: ProjectId; task: string; item: string }
/** The Thread it is asked in, the Harness that asks, and the sub-agent or
 * the side chat, where one does. */
type By = { thread: string; who: string; asker?: string }

function Asked({
  at: { engine, project },
  task,
  thread,
  item,
  who,
  asker,
  words,
  found,
}: FindProps & Omit<At, "project"> & By) {
  const live = useQuestion(engine, { project, task: thread, item })
  const body = live.state === "ready" ? live.view.items[0]?.body : undefined
  const question = body?.kind === "question" ? body : undefined
  // A Harness's permission is a call's title, as its path alone: what the
  // call does is in its turn, read beside it.
  const permission =
    question && !question.form && !byApp(question) && !byOther(question)
  const readTurn = useCallback(
    () => engine.call("agents.task", { thread, latest: 1 }, { project }),
    [engine, project, thread]
  )
  const turn = useRead(permission ? readTurn : null)
  const does = useMemo(
    () =>
      turn.state === "ready" ? letsOf(turn.value.items, item, who) : undefined,
    [turn, item, who]
  )
  const loading =
    live.state === "loading" || (permission && turn.state === "loading")
  const late = useLate()
  const waiting = loading && !late
  const why = waiting
    ? undefined
    : loading
      ? "Still reading the Question…"
      : live.state === "refused" && live.refusal.code !== "not_found"
        ? live.refusal.message
        : "This Question is gone."
  // No yes is given here to a call whose turn is not read: a notice posted
  // since is a page of its own, with no Question on it.
  const known =
    !permission ||
    (turn.state === "ready" && turn.value.items.some(({ id }) => id === item))
  const ready = useMemo(
    () => (question && known ? readyOf(question) : undefined),
    [question, known]
  )
  const over = useMemo(
    () => overOf(question, ready, why, does ?? (asker && `${asker} asks`)),
    [question, ready, why, does, asker]
  )
  const rows = useMemo(() => {
    if (waiting) return []
    const send = async (reply: Reply, said: string) => {
      await engine.command("agents.answer", { item, ...reply }, project)
      return { did: `Answered: ${said}`, back: true as const }
    }
    return askedRows(ready, words, { project, task, item }, send)
  }, [waiting, ready, words, engine, project, task, item])
  useLayoutEffect(
    () => found(rows, loading, over),
    [found, rows, loading, over]
  )
  return null
}

/** What a yes to Question `item` of `items` lets `who` do, by the call it is
 * about. */
export function letsOf(
  items: Item[],
  item: string,
  who: string
): string | undefined {
  const asked = items.find(({ id }) => id === item)
  if (asked?.body.kind !== "question") return undefined
  const kind = aboutOf(items, { ...asked, body: asked.body })
  return kind && allowsWords(who, kind)
}

type Send = (reply: Reply, said: string) => Promise<Did>

/** The rows that answer a Question: its ready answers, or, once words are
 * typed that it takes, those words; else the way to its Task. */
export function askedRows(
  ready: Ready | undefined,
  words: string,
  at: At,
  send: Send
): MenuRow[] {
  const show: MenuAct = {
    title: "Open the Task",
    icon: <ArrowRightIcon />,
    run: (window) => showTask(window, at.project, at.task),
  }
  if (!ready) return [{ id: `agents.asked.open.${at.item}`, ...show }]
  const { answers, own } = ready
  // A number alone chooses, till a word follows it.
  const named = placeIn(words) + 1
  if (words && own && !answers.some(({ number }) => number === named))
    return [
      {
        id: `agents.asked.own.${at.item}`,
        title: `“${words}”`,
        icon: <PencilIcon />,
        whole: true,
        verb: "Answer",
        here: async () => send(own(words), words),
        acts: [show],
      },
    ]
  const typed = own ? "" : words.toLowerCase()
  return answers
    .map((answer): MenuRow => ({
      id: `agents.asked.${at.item}.${answer.id}`,
      title: answer.name,
      detail: answer.about,
      // Its number is its sign: a tick would read as one given.
      icon: answer.number < 10 && (
        <KeyCaps keyOf={{ code: `Digit${answer.number}` }} />
      ),
      number: answer.number,
      aside: answer.recommended && "Recommended",
      whole: true,
      byHand: true,
      verb: "Answer",
      here: () => send(answer.reply, answer.name),
      acts: [show],
    }))
    .filter(({ title }) => title.toLowerCase().includes(typed))
}

/** What stands over the rows: what is asked, whole, as one says yes to a
 * command by it, and what it is about, at a glance. */
function overOf(
  question: QuestionBody | undefined,
  ready: Ready | undefined,
  why?: string,
  /** What it lets one do, or which sub-agent asks. */
  lets?: string
): Over {
  if (!question)
    return { placeholder: "Answer", head: why && <Quiet>{why}</Quiet> }
  const { title, note, about, state } = question
  const open = state === "open"
  // Whole where it is answered here; else as its card says it folded.
  const lead = ready ? ready.about : about ? leadOf(about) : note
  const holds = holdsOf(about ?? "")
  return {
    ...(ready?.own && { typed: true as const }),
    placeholder: ready?.own ? "Or answer in your own words" : "Find an answer",
    head: (
      <>
        {lets && <Quiet>{lets}</Quiet>}
        <h3 className="max-h-40 overflow-y-auto text-ui font-semibold wrap-anywhere whitespace-pre-wrap">
          {ready?.title ?? readsOf(question, title)}
        </h3>
        {ready?.decides && <Quiet>{ready.decides}</Quiet>}
        {lead && (
          <p
            className={cn(
              "text-ui wrap-anywhere whitespace-pre-line text-muted-foreground",
              !ready && "line-clamp-3"
            )}
          >
            {lead}
          </p>
        )}
        {!open ? (
          <Quiet>{endedWords(question)}</Quiet>
        ) : (
          !ready && holds.length > 0 && <Quiet>{holds.join(" · ")}</Quiet>
        )}
      </>
    ),
  }
}

/** How one that ended meanwhile, here or elsewhere, ended. */
function endedWords(question: QuestionBody): string {
  const { kind, decided } = answeredOf(question)
  return kind === "chose" || kind === "own" ? `Answered: ${decided}` : decided
}

const Quiet = ({ children }: { children: string }) => (
  <p className="text-meta text-muted-foreground">{children}</p>
)
