/**
 * What the Banda menu looks into of a Task that asks (ADR 0233, decisions
 * 3 and 4): its first Question, read in its own Task, and answered there by
 * the one door, `agents.answer`. No ready answer is chosen till the Person
 * moves to it or presses its number, so an Enter too many sends nothing.
 */
import { type ProjectId, Refused } from "@banda/contract"
import { KeyCaps } from "@banda/ui/components/kbd"
import { READ_AGAIN, useLive } from "@banda/ui/hooks/use-live"
import type {
  Did,
  FindProps,
  Led,
  MenuAct,
  MenuRow,
  Over,
} from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import { cn } from "@banda/ui/lib/utils"
import { mayChange } from "@banda/ui/status"
import { ArrowRightIcon, PencilIcon } from "lucide-react"
import { useLayoutEffect, useMemo } from "react"
import { answeredOf, holdsOf, leadOf } from "../asking/asking"
import { bare, readyOf, type Reply } from "../asking/ready"
import type { QuestionBody } from "../thread/asks"
import { useLate } from "../use-late"
import { showTask } from "./answering"

/** What of its Task changes a Question. */
const CHANGES = ["question.answered", "question.closed", "thread.deleted"]

/** The Question `item` asks, for the menu to look into; none for a Task
 * that asks nothing, whose machine is away, or that its Person only reads. */
export function asksIn(item: Listed, project: ProjectId): Led | undefined {
  const [first] = item.mark === "asking" ? (item.asks ?? []) : []
  if (!first || item.away || !mayChange(item)) return undefined
  const at = { task: item.id, item: first.by }
  return {
    verb: "Answer",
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
  const body = live.state === "ready" ? live.view.items[0]?.body : undefined
  const question = body?.kind === "question" ? body : undefined
  const loading = live.state === "loading"
  const late = useLate()
  const why = loading
    ? late
      ? "Still reading the Question…"
      : undefined
    : live.state === "refused" && live.refusal.code !== "not_found"
      ? live.refusal.message
      : "This Question is gone."
  const over = useMemo(() => overOf(question, why), [question, why])
  const rows = useMemo(() => {
    if (loading && !late) return []
    const send = async (reply: Reply, said: string) => {
      await engine.command("agents.answer", { item, ...reply }, project)
      return { did: `Answered: ${said}`, back: true as const }
    }
    return askedRows(question, words, { project, task, item }, send)
  }, [loading, late, question, words, engine, project, task, item])
  useLayoutEffect(
    () => found(rows, loading, over),
    [found, rows, loading, over]
  )
  return null
}

/** The number `words` are, 1 to 9; 0 for any other words. */
const numberIn = (words: string) => (/^[1-9]$/.test(words) ? +words : 0)

type Send = (reply: Reply, said: string) => Promise<Did>

/** The rows that answer `question`: its ready answers, or, once words are
 * typed that it takes, those words; else the way to its Task. */
export function askedRows(
  question: QuestionBody | undefined,
  words: string,
  at: At,
  send: Send
): MenuRow[] {
  const show: MenuAct = {
    title: "Open the Task",
    icon: <ArrowRightIcon />,
    run: (window) => showTask(window, at.project, at.task),
  }
  const ready = question?.state === "open" ? readyOf(question) : undefined
  if (!ready) return [{ id: `agents.asked.open.${at.item}`, ...show }]
  // A number alone chooses, till a word follows it.
  if (words && ready.own && !ready.answers[numberIn(words) - 1]) {
    const reply = ready.own(words)
    return [
      {
        id: `agents.asked.own.${at.item}`,
        title: `“${words}”`,
        icon: <PencilIcon />,
        whole: true,
        verb: "Answer",
        here: async () => {
          if ("refused" in reply)
            throw new Refused({ code: "invalid", message: reply.refused })
          return send(reply, words)
        },
        acts: [show],
      },
    ]
  }
  const typed = ready.own ? "" : words.toLowerCase()
  return ready.answers.flatMap((answer, place): MenuRow[] =>
    answer.name.toLowerCase().includes(typed)
      ? [
          {
            id: `agents.asked.${at.item}.${answer.id}`,
            title: answer.name,
            detail: answer.about,
            // Its number is its sign: a tick would read as one given.
            icon: place < 9 && (
              <KeyCaps keyOf={{ code: `Digit${place + 1}` }} />
            ),
            aside: answer.recommended && "Recommended",
            whole: true,
            byHand: true,
            verb: "Answer",
            here: () => send(answer.reply, answer.name),
            acts: [show],
          },
        ]
      : []
  )
}

/** What stands over the rows: what is asked, whole, as one says yes to a
 * command by it, and what it is about, at a glance. */
function overOf(question: QuestionBody | undefined, why?: string): Over {
  if (!question)
    return { placeholder: "Answer", head: why && <Quiet>{why}</Quiet> }
  const { title, note, about, state } = question
  const open = state === "open"
  const ready = open ? readyOf(question) : undefined
  // Whole where it is answered here; else as its card says it folded.
  const lead = ready ? ready.about : about ? leadOf(about) : note
  const more = ["This one is answered in its Task", ...holdsOf(about ?? "")]
  return {
    ...(ready?.own && { typed: true as const }),
    placeholder: ready?.own ? "Or answer in your own words" : "Find an answer",
    head: (
      <>
        <h3 className="max-h-40 overflow-y-auto text-ui font-semibold wrap-anywhere whitespace-pre-wrap">
          {ready?.title ?? bare(title)}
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
