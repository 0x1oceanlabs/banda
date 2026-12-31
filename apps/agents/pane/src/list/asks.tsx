/**
 * What the Banda menu looks into of a Task that asks (ADR 0233, decisions
 * 3 and 4): its first Question, read in its own Task, and answered there by
 * the one door, `agents.answer`. No ready answer is chosen till the Person
 * moves to it or presses its number, so an Enter too many sends nothing.
 */
import type { Engine, ProjectId } from "@banda/contract"
import { useReach } from "@banda/core/react"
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
import { mayChange } from "@banda/ui/status"
import { ArrowRightIcon, CheckIcon, PencilIcon, XIcon } from "lucide-react"
import { useLayoutEffect, useMemo } from "react"
import { answeredOf, holdsOf, leadOf, plain } from "../asking/asking"
import { type ReadyAnswer, readyOf, type Reply } from "../asking/ready"
import type { QuestionBody } from "../thread/asks"
import { showTask } from "./answering"

/** What of its Task changes a Question. */
const CHANGES = ["question.answered", "question.closed", "thread.deleted"]

/** The Question `item` asks, for the menu to look into; none for a Task
 * that asks nothing, whose machine is away, or that its Person only reads. */
export function asksIn(item: Listed, project: ProjectId): Led | undefined {
  const [first] = item.mark === "asking" ? (item.asks ?? []) : []
  if (!first || item.away || !mayChange(item)) return undefined
  const at = { project, task: item.id, item: first.by }
  return {
    verb: "Answer",
    inside: {
      id: `agents.asked.${first.by}`,
      label: item.title,
      numbered: true,
      Find: ({ words, found }) => (
        <FindAsked at={at} words={words} found={found} />
      ),
    },
  }
}

type At = { project: ProjectId; task: string; item: string }
type Says = Pick<FindProps, "words" | "found"> & { at: At }

function FindAsked(props: Says) {
  const { engine } = useReach(props.at.project, undefined)
  return engine && <Asked {...props} engine={engine} />
}

function Asked({ engine, at, words, found }: Says & { engine: Engine }) {
  const { project, task, item } = at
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
  const over = useMemo(() => overOf(question, loading), [question, loading])
  const rows = useMemo(() => {
    if (loading) return []
    const send = async (reply: Reply, said: string) => {
      await engine.command("agents.answer", { item, ...reply }, project)
      return { did: `Answered: ${said}`, back: true as const }
    }
    return askedRows(question, words, at, send)
  }, [loading, question, words, at, engine, item, project])
  useLayoutEffect(
    () => found(rows, loading, over),
    [found, rows, loading, over]
  )
  return null
}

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
  if (words && ready.own) {
    const reply = ready.own(words)
    return [
      {
        id: `agents.asked.own.${at.item}`,
        title: `“${words}”`,
        icon: <PencilIcon />,
        verb: "Answer",
        here: async () => {
          if ("refused" in reply) throw new Error(reply.refused)
          return send(reply, words)
        },
        acts: [show],
      },
    ]
  }
  const typed = words.toLowerCase()
  return ready.answers.flatMap((answer, place): MenuRow[] =>
    answer.name.toLowerCase().includes(typed)
      ? [
          {
            id: `agents.asked.${at.item}.${answer.id}`,
            title: answer.name,
            detail: answer.about,
            icon: signOf(answer),
            aside: answer.recommended && "Recommended",
            keys: place < 9 && (
              <KeyCaps keyOf={{ code: `Digit${place + 1}` }} />
            ),
            byHand: true,
            verb: "Answer",
            here: () => send(answer.reply, answer.name),
            acts: [show],
          },
        ]
      : []
  )
}

const signOf = ({ declines }: ReadyAnswer) =>
  declines ? <XIcon /> : <CheckIcon />

/** What stands over the rows: what is asked, whole, as one says yes to a
 * command by it, and what it is about, at a glance. */
function overOf(question: QuestionBody | undefined, loading: boolean): Over {
  if (!question)
    return {
      placeholder: "Answer",
      head: loading ? undefined : <Quiet>This Question is gone.</Quiet>,
    }
  const { title, note, about, state } = question
  const ready = state === "open" ? readyOf(question) : undefined
  const lead = about ? leadOf(about) : note
  const more = about ? [...holdsOf(about)] : []
  return {
    placeholder: ready?.own ? "Or answer in your own words" : "Find an answer",
    head: (
      <>
        <h3 className="max-h-40 overflow-y-auto text-ui font-semibold wrap-anywhere whitespace-pre-wrap">
          {plain(title)}
        </h3>
        {lead && (
          <p className="line-clamp-3 text-ui text-muted-foreground">{lead}</p>
        )}
        {state !== "open" ? (
          <Quiet>{answeredOf(question).decided}</Quiet>
        ) : !ready ? (
          <Quiet>This one is answered in its Task.</Quiet>
        ) : (
          more.length > 0 && <Quiet>{`In its Task: ${more.join(" · ")}`}</Quiet>
        )}
      </>
    ),
  }
}

const Quiet = ({ children }: { children: string }) => (
  <p className="text-meta text-muted-foreground">{children}</p>
)
