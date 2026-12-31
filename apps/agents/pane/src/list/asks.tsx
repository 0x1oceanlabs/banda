/**
 * What the Banda menu looks into of a Task that asks (ADR 0233, decisions
 * 3 and 4): its first Question, read in its own Task, and answered there by
 * the one door, `agents.answer`. No ready answer is chosen till the Person
 * moves to it or presses its number, so an Enter too many sends nothing.
 */
import type { ProjectId } from "@banda/contract"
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
import { placeIn } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import { mayChange } from "@banda/ui/status"
import {
  ArrowRightIcon,
  MessageCircleQuestionIcon,
  PencilIcon,
} from "lucide-react"
import { useLayoutEffect, useMemo } from "react"
import { answeredOf, holdsOf, leadOf } from "../asking/asking"
import { useQuestion } from "../asking/live"
import { type Ready, readyOf, type Reply } from "../asking/ready"
import { unmarked } from "../entries/parts/messageText"
import type { QuestionBody } from "../thread/asks"
import { useLate } from "../use-late"
import { showTask } from "./answering"

/** The Question `item` asks, for the menu to look into; none for a Task
 * that asks nothing, whose machine is away, or that its Person only reads. */
export function asksIn(item: Listed, project: ProjectId): Led | undefined {
  const [first] = item.mark === "asking" ? (item.asks ?? []) : []
  if (!first || item.away || !mayChange(item)) return undefined
  const at = { task: item.id, item: first.by }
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

function Asked({
  at: { engine, project },
  task,
  item,
  words,
  found,
}: FindProps & Omit<At, "project">) {
  const live = useQuestion(engine, { project, task, item })
  const body = live.state === "ready" ? live.view.items[0]?.body : undefined
  const question = body?.kind === "question" ? body : undefined
  const loading = live.state === "loading"
  const late = useLate()
  const waiting = loading && !late
  const why = waiting
    ? undefined
    : loading
      ? "Still reading the Question…"
      : live.state === "refused" && live.refusal.code !== "not_found"
        ? live.refusal.message
        : "This Question is gone."
  const ready = useMemo(() => question && readyOf(question), [question])
  const over = useMemo(
    () => overOf(question, ready, why),
    [question, ready, why]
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
  // A number alone chooses, till a word follows it.
  const { answers, own } = ready
  // A number alone chooses, till a word follows it.
  if (words && own && !answers[placeIn(words)])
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
    .map((answer, place): MenuRow => ({
      id: `agents.asked.${at.item}.${answer.id}`,
      title: answer.name,
      detail: answer.about,
      // Its number is its sign: a tick would read as one given.
      icon: place < 9 && <KeyCaps keyOf={{ code: `Digit${place + 1}` }} />,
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
  why?: string
): Over {
  if (!question)
    return { placeholder: "Answer", head: why && <Quiet>{why}</Quiet> }
  const { title, note, about, state } = question
  const open = state === "open"
  // Whole where it is answered here; else as its card says it folded.
  const lead = ready ? ready.about : about ? leadOf(about) : note
  const more = ["This one is answered in its Task", ...holdsOf(about ?? "")]
  return {
    ...(ready?.own && { typed: true as const }),
    placeholder: ready?.own ? "Or answer in your own words" : "Find an answer",
    head: (
      <>
        <h3 className="max-h-40 overflow-y-auto text-ui font-semibold wrap-anywhere whitespace-pre-wrap">
          {ready?.title ?? unmarked(title)}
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
          !ready && <Quiet>{more.join(" · ")}</Quiet>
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
