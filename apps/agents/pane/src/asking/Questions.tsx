import {
  useCallback,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { ItemId, ToolKind } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { FadeText, isCut } from "@banda/ui/components/fade-text"
import { stopFollowing } from "@banda/ui/components/message-scroller"
import { useNow } from "@banda/ui/hooks/use-now"
import { useRead } from "@banda/ui/hooks/use-read"
import { watchWidth } from "@banda/ui/hooks/use-wider-than"
import { FIELDS, placeIn } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import { short } from "@banda/ui/lib/words"
import { outsideHint } from "@banda/ui/lib/links"
import {
  Trace,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import {
  ChevronDownIcon,
  ChevronUpIcon,
  MessageSquareIcon,
  ShieldQuestionIcon,
  TableIcon,
} from "lucide-react"
import { AnsweredLine } from "./AnsweredLine"
import { Docked } from "../entries/parts/Card"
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
  holdsOf,
  leadOf,
  pageName,
  plain,
  type Press,
  waitsFor,
  wordsOf,
} from "./asking"
import type { Values } from "./form"
import { EDGED, Foot, KeysReach } from "./Foot"
import {
  AskTitle,
  type FormKeys,
  QuestionForm,
  TITLE,
  Words,
} from "./QuestionForm"
import { useMarked } from "./useMarked"
import { takeNumber } from "../composer/drafts"
import { kept } from "../thread/kept"
import { type Asked, byHarness, type QuestionBody } from "../thread/asks"

/** How a Question is answered: with one of its choices, and what its form
 * holds. */
export type Answer = (choice: string, values?: Values) => void

/** What a key free in the Pane does to the Question the keys answer: Esc
 * says no, Enter gives the main answer, a number goes to the Person's own
 * words if it is theirs; and what Enter and Send do in the message box
 * before they send, `marked`: they give the answer its number marks, or go
 * to those words (#5759). Whether it did. */
export type AnswerKeys = (
  answer: "decline" | "main" | "marked" | { number: string }
) => boolean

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
 * asks one field at a time. A sub-agent's names who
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
  onAnswer: give,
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
  // The message box under it, whose number marks an answer of the card the
  // keys answer.
  const { thread } = useThreadAround()
  const { mark, named, take } = useMarked(thread, !!keys)
  const marked = form ? undefined : choices[mark]
  const formKeys = useRef<FormKeys>(null)
  const unmark = () => {
    if (thread !== null) takeNumber(thread)
  }
  const onAnswer: Answer = (choice, values) => {
    // A number that marks nothing here is words.
    if (marked || formKeys.current?.marked) unmark()
    give(choice, values)
  }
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
  // A form's Enter goes to its field shown: Next, or Submit on the last.
  useImperativeHandle(keys, () => (answer) => {
    const inForm = formKeys.current
    if (typeof answer === "object")
      return inForm?.toWords?.(placeIn(answer.number)) ?? false
    if (answer === "marked") {
      if (!(inForm?.has(named) ?? choices[named])) return false
      // Enter never sends it, nor gives an answer not seen marked.
      if (mark < 0) take()
      else if (inForm) inForm.giveMarked()
      else if (marked && !answering) onAnswer(marked.id)
      return true
    }
    if (answer === "main" && form) return inForm?.enter() ?? false
    const choice =
      answer === "decline" ? answers.decline : (marked ?? answers.main)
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
      if (!formKeys.current?.enter()) return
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
  // Under the title: what it means, what it decides, what it is about.
  const says = (
    <>
      {note && (
        <p className="mt-1 text-ui wrap-break-word text-muted-foreground">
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
        <pre className="mt-3 max-h-32 overflow-auto rounded-control bg-foreground/5 px-3 py-2 font-mono text-code break-all whitespace-pre-wrap">
          {detail}
        </pre>
      )}
    </>
  )
  const card = (
    <Docked
      label={headline(title)}
      className={cn(
        // Its edge is what waits for the Person, the one colour beside the
        // sign's (Roma, 2026-12-29): 16 px from it to the words.
        "flex flex-col rounded-tile [border-color:color-mix(in_srgb,var(--attention)_40%,var(--border))] p-3.75 *:shrink-0",
        // A row of the line over the composer led to it: lit a moment.
        "outline-2 -outline-offset-2 outline-transparent transition-[outline-color] duration-500 in-data-marked:outline-attention motion-reduce:transition-none"
      )}
      onKeyDown={pick}
    >
      <div className="flex h-6 items-center gap-2">
        <span className="flex min-w-0 items-center gap-2 text-meta text-muted-foreground">
          <AskMark />
          <span className="truncate">
            {start
              ? startHead(shortName)
              : who
                ? `${who} asks · ${short(item.at, now)}`
                : "Needs you"}
          </span>
        </span>
        {discussion && (
          <Button
            type="button"
            className={cn(EDGED, "ml-auto rounded-small font-normal")}
            size="xs"
            variant="outline"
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
          marked={marked}
          answering={answering}
          onAnswer={onAnswer}
        />
      )}
      {!start &&
        (form && moves_to === undefined ? (
          <QuestionForm
            title={title}
            form={form}
            escStops={escStops}
            choices={choices}
            agentAsk={agentAsk}
            discussion={address}
            mark={mark}
            onUnmark={unmark}
            answering={answering}
            onAnswer={onAnswer}
            enter={formKeys}
          >
            {says}
          </QuestionForm>
        ) : (
          <>
            {form ? (
              <AskTitle>{title}</AskTitle>
            ) : (
              !(asker && detail === words) && (
                <p className={cn(TITLE, "mt-2")}>{words}</p>
              )
            )}
            {says}
            {moves_to !== undefined ? (
              <SwitchAskBody
                engine={engine}
                to={moves_to}
                form={form}
                choices={choices}
                marked={mark === 0}
                answering={answering}
                onAnswer={onAnswer}
                enter={formKeys}
              />
            ) : (
              <div className="mt-4">
                <Foot
                  {...answers}
                  // Each also takes its number, in the Harness's order.
                  numbered={choices}
                  marked={marked}
                  main={
                    answers.main && {
                      choice: answers.main,
                      name: plain(answers.main.name),
                      onClick: () => answers.main && onAnswer(answers.main.id),
                    }
                  }
                  answering={answering}
                  onAnswer={(choice) => onAnswer(choice.id)}
                />
              </div>
            )}
          </>
        ))}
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

/** A Question's first words (ADR 0191) open its full markdown in place.
 * Only plain text that fits in two lines has nothing more to show. It has
 * no box of its own: on this card an edge says "press to answer". */
function About({ children }: { children: string }) {
  const [open, setOpen] = useState(false)
  const [cut, setCut] = useState(false)
  const button = useRef<HTMLButtonElement>(null)
  const [lead, holds] = useMemo(
    () => [leadOf(children), holdsOf(children)] as const,
    [children]
  )
  const plainText = lead === children.trim()
  const measure = useCallback(
    (element: HTMLSpanElement) =>
      watchWidth(element, () => setCut(isCut(element))),
    []
  )
  // It is closed from its end, which goes up as its words go: the button
  // stays before the Person.
  const opened = useRef(false)
  useLayoutEffect(() => {
    if (opened.current && !open)
      button.current?.scrollIntoView({ block: "nearest" })
    opened.current = open
  }, [open])
  const preview = lead && (
    <FadeText
      data-wrap=""
      ref={plainText ? measure : undefined}
      className="block text-ui text-muted-foreground"
    >
      {lead}
    </FadeText>
  )
  if (!open && plainText && !cut)
    return preview && <div className="mt-1">{preview}</div>
  return (
    <div className="mt-1 min-w-0">
      {open && <Words part="about">{children}</Words>}
      <button
        ref={button}
        type="button"
        className="group/about flex w-full min-w-0 flex-col gap-1 rounded-small text-left outline-none focus-visible:ring-2 focus-visible:ring-ring"
        aria-expanded={open}
        onClick={(event) => {
          // Grow downward even when the chat was following its end.
          if (!open) stopFollowing(event.currentTarget)
          setOpen(!open)
        }}
      >
        {!open && preview}
        <span className="flex min-h-6 w-full flex-wrap items-center gap-x-1 text-meta">
          {open ? (
            <ChevronUpIcon className="size-3.5" />
          ) : (
            <ChevronDownIcon className="size-3.5" />
          )}
          <span className="underline-offset-2 group-hover/about:underline">
            {open ? "Hide context" : "Show full context"}
          </span>
          {!open && holds.length > 0 && (
            <span className="ml-auto flex items-center gap-1 text-muted-foreground">
              {holds.includes("Table") && <TableIcon className="size-3.5" />}
              {holds.join(" · ")}
            </span>
          )}
        </span>
      </button>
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
