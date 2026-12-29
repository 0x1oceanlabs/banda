import { useCallback, useImperativeHandle, useMemo, useRef } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { ItemId, ToolKind } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { useNow } from "@banda/ui/hooks/use-now"
import { useRead } from "@banda/ui/hooks/use-read"
import { FIELDS } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import { short } from "@banda/ui/lib/words"
import { outsideHint } from "@banda/ui/lib/links"
import {
  Trace,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import { MessageSquareIcon, ShieldQuestionIcon } from "lucide-react"
import { AnsweredLine } from "./AnsweredLine"
import { Docked } from "../entries/parts/Card"
import { useClamp } from "../entries/parts/clamp"
import { AskMark } from "./AskMark"
import { CrewStartBody } from "./CrewStart"
import { SwitchAskBody } from "./SwitchAsk"
import { startHead } from "../thread/crew"
import { useQuestionSource } from "../thread/Outcome"
import { ProposedPlan } from "../entries/parts/ProposedPlan"
import { PartTables, QuestionTables } from "../table/look"
import { useThreadAround } from "../thread/context"
import {
  answersOf,
  beforeLine,
  choiceAt,
  answeredOf,
  headline,
  leadOf,
  pageName,
  plain,
  type Press,
  waitsFor,
  wordsOf,
} from "./asking"
import { asked, isFirsts, type Values } from "./form"
import { Foot, KeysReach } from "./Foot"
import { QuestionForm, Words } from "./QuestionForm"
import { kept } from "../thread/kept"
import { type Asked, byHarness, type QuestionBody } from "../thread/asks"

/** How a Question is answered: with one of its choices, and what its form
 * holds. */
export type Answer = (choice: string, values?: Values) => void

/** What a key free in the Pane does to the Question in the drawer: Esc
 * says no, Enter gives the main answer; whether it did. */
export type AnswerKeys = (answer: "decline" | "main") => boolean

/**
 * A Question in the Thread. While it waits it is `card`, where its Thread
 * answers it in the chat (ADR 0199); where it docks on the composer (ADR
 * 0058, decision 6), one line in the colour of what waits for the Person.
 * Answered, it is its line, what was asked over what was decided (#3439). A plan
 * Claude Code asks to carry out is the plan's card, with that line in it,
 * or the Question's card under it.
 */
export function Question({
  question,
  item,
  pointer,
  card,
  askedAt,
  agent,
  task,
}: {
  question: QuestionBody
  /** Its entry. */
  item: ItemId
  /** The entry here that points at another Task's Question. */
  pointer?: string
  card?: React.ReactNode
  /** When it was asked, which its line says opened. */
  askedAt?: number
  /** Who it asked for, which its line says opened: "Claude". */
  agent?: string
  /** The Task that asked, where it stands in another's chat (#3493). */
  task?: string
}) {
  const { thread } = useThreadAround()
  const answers = question.state === "open" ? card : undefined
  const line = answers ? undefined : question.state === "open" ? (
    <WaitingLine title={waitsFor(question)} />
  ) : (
    <AnsweredLine
      answered={answeredOf(question)}
      about={question.about ? leadOf(question.about) : question.note}
      askedAt={askedAt}
      answeredAt={question.answered_at}
      answeredBy={question.answered_by}
      agent={agent}
      task={task}
    />
  )
  return (
    <QuestionTables value={{ thread, entry: pointer ?? item, question }}>
      {question.plan === undefined ? (
        (answers ?? line)
      ) : (
        <div className="flex flex-col gap-3">
          <PartTables part="plan">
            <ProposedPlan text={question.plan}>{line}</ProposedPlan>
          </PartTables>
          {answers}
        </div>
      )}
    </QuestionTables>
  )
}

function WaitingLine({ title }: { title: string }) {
  return (
    <Trace>
      <TraceLine className="text-attention">
        <TraceIcon>
          <ShieldQuestionIcon />
        </TraceIcon>
        <TraceTitle className="whitespace-normal">
          {`Waiting for you: ${title}`}
        </TraceTitle>
      </TraceLine>
    </Trace>
  )
}

/**
 * The Question that waits for the Person: what it asks in words, the
 * command it is about in mono, and its answers with their keys. It stands
 * in the chat where it was asked (ADR 0199). Esc says no and Enter gives the main answer from anywhere in the
 * Pane, by way of `keys`; 1–9 pick a choice from within the card. A form
 * asks one field at a time, the one asked now being the card's title. A sub-agent's names who
 * asks: "Reviewer asks · 2m" (ADR 0103, decision 28). An App's has its
 * quiet line under what it asks: what each answer means. One an Agent
 * asked with Banda's `ask` says what it is about under its title, and
 * marks the answer its Agent would choose (ADR 0191).
 */
export function QuestionCard({
  discussion,
  engine,
  project,
  item,
  about,
  asker,
  name,
  short: shortName = name,
  answering,
  onAnswer,
  keys,
  escStops,
}: {
  /** The engine of its Task's machine, which reads a move's limits and
   * what was decided before. */
  engine: Engine
  /** Its Task's Project, where what was decided before is read. */
  project: ProjectId
  item: Asked
  discussion?: { task: string; open: () => void; go: (id: string) => void }
  /** The kind of tool call it asks about, if any. */
  about?: ToolKind
  /** What names the sub-agent that asks; none for the Agent's own. */
  asker?: string
  /** The Agent's Harness, as the words say who asks. */
  name: string
  /** Its short name, "Claude", who wants to start a Crew. */
  short?: string
  answering: boolean
  onAnswer: Answer
  keys?: React.Ref<AnswerKeys>
  /** While a turn runs beside a Question, Stop takes Esc. */
  escStops?: boolean
}) {
  // `told`: what it is about, in the asker's words (ADR 0191).
  const {
    title,
    choices,
    form,
    start,
    note,
    moves_to,
    about: told,
    on,
  } = item.body
  const agentAsk = kept(item.body)
  const now = useNow(MINUTE)
  // What the Person answered last on the page it decides (#3445): the
  // engine's pick, read once as it opens, and nothing while it reads.
  const readBefore = useCallback(
    () => engine.call("agents.decisions", { on, answered: true }, { project }),
    [engine, project, on]
  )
  const decided = useRead(on ? readBefore : null)
  // The engine's pick, if answered: one older than `answered` sends all.
  const first =
    decided.state === "ready" ? decided.value.decisions[0] : undefined
  const before = first?.state === "answered" ? first : undefined
  const { words, detail } = wordsOf(item.body, about, name)
  const answers = answersOf(choices)
  const fields = useMemo(() => asked(form ?? []), [form])
  const several = moves_to === undefined && fields.length > 1
  // A Harness that asks several puts the first's question in the title,
  // and leaves the first itself with its label alone.
  const firstAsks = several && isFirsts(title, fields) ? title : undefined
  const says =
    !firstAsks &&
    !fields.some((field) => field.description?.trim() === title.trim())
  // A form's Enter goes to its field shown: Next, or Submit on the last.
  const formEnter = useRef<() => boolean>(null)
  useImperativeHandle(keys, () => (answer) => {
    if (answer === "main" && form) return formEnter.current?.() ?? false
    const choice = answer === "decline" ? answers.decline : answers.main
    if (!choice) return false
    if (!answering) onAnswer(choice.id)
    return true
  })
  const pick = (event: React.KeyboardEvent) => {
    if (typing(event.target) || modded(event)) return
    const choice = choiceAt(choices, event.key)
    // A move's first answer takes what is ticked; a form's answers go
    // with what it was filled with.
    if (moves_to !== undefined && choice === choices[0]) {
      if (!formEnter.current?.()) return
    } else {
      if (!choice || form) return
      if (!answering) onAnswer(choice.id)
    }
    event.preventDefault()
    event.stopPropagation()
  }
  // In the chat each says who asks, as several may wait; an App's says it
  // in its own words.
  const who = asker ?? (byHarness(item.body) ? shortName : undefined)
  const address = discussion && {
    project,
    task: discussion.task,
    question: item.id,
  }
  useQuestionSource(address, item, { who, words, detail, onGo: discussion?.go })
  const card = (
    <Docked
      label={headline(title)}
      className={cn(
        // A block: a plain fill, no edge, 12 px to its words (#5716).
        "flex flex-col border-0 p-3 *:shrink-0",
        // A row of the line over the composer led to it: lit a moment.
        "outline-2 -outline-offset-2 outline-transparent transition-[outline-color] duration-500 in-data-marked:outline-attention motion-reduce:transition-none"
      )}
      onKeyDown={pick}
    >
      <div className="flex h-6 items-center gap-2">
        {start ? (
          <span className="shrink-0 text-meta text-muted-foreground">
            {startHead(shortName)}
          </span>
        ) : (
          // The colour is the sign's alone (#5714, rule 4).
          <span className="flex min-w-0 items-center gap-2 text-meta text-muted-foreground">
            <AskMark />
            <span className="truncate">
              {who ? `${who} asks · ${short(item.at, now)}` : "Needs you"}
            </span>
          </span>
        )}
        {discussion && (
          <Button
            type="button"
            className="-mr-2 ml-auto text-muted-foreground"
            size="xs"
            variant="ghost"
            disabled={answering}
            title="Discuss this question in Side chat"
            onClick={discussion.open}
          >
            <MessageSquareIcon className="size-3.5" />
            Side chat
          </Button>
        )}
      </div>
      {start && (
        <CrewStartBody
          start={start}
          choices={choices}
          answering={answering}
          onAnswer={onAnswer}
        />
      )}
      {!start && (
        <>
          {several ? (
            // The question asked now is the title, in the form: what the
            // form says over all of them, if more, is the quiet line.
            says && (
              <Words
                part="title"
                className="mt-1 max-h-64 shrink-0 overflow-y-auto text-muted-foreground"
              >
                {title}
              </Words>
            )
          ) : form ? (
            <Words
              part="title"
              className="mt-1 max-h-64 shrink-0 overflow-y-auto font-medium"
            >
              {title}
            </Words>
          ) : (
            !(asker && detail === words) && (
              <p className="mt-1 text-ui font-medium wrap-break-word">
                {words}
              </p>
            )
          )}
          {note && (
            <p className="text-ui wrap-break-word text-muted-foreground">
              {note}
            </p>
          )}
          {on && <Decides page={on} />}
          {before && (
            <p className="mt-1 truncate text-meta text-muted-foreground">
              {beforeLine(before)}
            </p>
          )}
          {told && <About>{told}</About>}
          {detail && (
            <pre className="mt-2 max-h-32 overflow-auto rounded-control bg-foreground/5 px-3 py-2 font-mono text-code break-all whitespace-pre-wrap">
              {detail}
            </pre>
          )}
          <div className={several ? "mt-1" : "mt-3"}>
            {moves_to !== undefined ? (
              <SwitchAskBody
                engine={engine}
                to={moves_to}
                form={form}
                choices={choices}
                answering={answering}
                onAnswer={onAnswer}
                enter={formEnter}
              />
            ) : form ? (
              <QuestionForm
                form={form}
                first={firstAsks}
                escStops={escStops}
                choices={choices}
                agentAsk={agentAsk}
                discussion={address}
                answering={answering}
                onAnswer={onAnswer}
                enter={formEnter}
              />
            ) : (
              <Foot
                {...answers}
                // Each also takes its number, in the Harness's order.
                numberOf={(choice) => String(choices.indexOf(choice) + 1)}
                main={
                  answers.main && {
                    name: plain(answers.main.name),
                    onClick: () => answers.main && onAnswer(answers.main.id),
                  }
                }
                answering={answering}
                onAnswer={(choice) => onAnswer(choice.id)}
              />
            )}
          </div>
        </>
      )}
    </Docked>
  )
  return <KeysReach value={!!keys}>{card}</KeysReach>
}

const MINUTE = 60_000

/** The page a Question decides, a pull request's or an issue's, a click
 * away (#3445). It opens on GitHub, which alone says which it is: the
 * engine keeps an issue's page as a pull request's too. */
function Decides({ page }: { page: string }) {
  return (
    <p className="mt-1 text-meta wrap-anywhere">
      <a
        href={page}
        target="_blank"
        rel="noreferrer"
        title={outsideHint(page)}
        className="font-medium text-ring underline underline-offset-2"
      >
        {pageName(page)}
      </a>
    </p>
  )
}

/** What a Question is about (ADR 0191), as a reply is drawn: its picture
 * and its table are seen at once, and one longer than its room ends in a
 * fade with "Show more" under it. */
function About({ children }: { children: string }) {
  const clamp = useClamp("max-h-70", "scroll-fade-b-12")
  return (
    <div {...clamp.scope} className="mt-1 flex min-w-0 flex-col">
      <div {...clamp.box("min-w-0")}>
        <Words part="about">{children}</Words>
      </div>
      {/* 12 px to its words' edge, 8 over them. */}
      <div className="-ml-2 flex *:mt-1">{clamp.toggle}</div>
    </div>
  )
}

/** Whether `target` is a field that takes text, where a number is typed. */
function typing(target: EventTarget): boolean {
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable ||
      target instanceof HTMLTextAreaElement ||
      (target instanceof HTMLInputElement &&
        !["radio", "checkbox"].includes(target.type)))
  )
}

function modded(event: React.KeyboardEvent): boolean {
  return event.altKey || event.ctrlKey || event.metaKey || event.shiftKey
}

/** What takes Enter for itself, beside a field: a control it would
 * press. */
const CONTROLS =
  "button,a[href],summary,[role=button],[role=checkbox],[role=menuitem],[role=option],[role=radio],[role=switch],[role=tab],[role=slider],[data-takes-keys]"

/**
 * A key pressed in the Thread Pane `pane`, as {@link keyAnswer} reads it;
 * none for one pressed outside its page, in a menu or a dialog it opened.
 * `composer` holds the composer, whose text field takes Enter to send;
 * `written` says whether it held a message as the key went down.
 */
export function pressOf(
  event: React.KeyboardEvent,
  pane: Element | null,
  composer: Element | null,
  written: boolean
): Press | undefined {
  // Holding Enter to reveal a Question or Esc to close Quick Look must
  // never answer the Question too.
  if (event.repeat) return undefined
  const target = event.target
  if (!(target instanceof Element) || !pane?.contains(target)) return undefined
  const inComposer =
    target instanceof HTMLElement &&
    target.isContentEditable &&
    composer?.contains(target) === true
  return {
    key: event.key,
    mods: modded(event),
    composing: event.nativeEvent.isComposing,
    taken: event.nativeEvent.defaultPrevented,
    on: inComposer
      ? "composer"
      : target.closest(FIELDS)
        ? "field"
        : target.closest(CONTROLS)
          ? "control"
          : "other",
    written: inComposer && written,
  }
}
