import {
  useCallback,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
} from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Choice, ItemId, ToolKind } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { useNow } from "@banda/ui/hooks/use-now"
import { useRead } from "@banda/ui/hooks/use-read"
import { FIELDS } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import { short } from "@banda/ui/lib/words"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import {
  Trace,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import {
  ChevronDownIcon,
  ChevronRightIcon,
  ChevronUpIcon,
  ShieldQuestionIcon,
} from "lucide-react"
import { AnsweredLine } from "./AnsweredLine"
import { Docked } from "../entries/parts/Card"
import { AskMark } from "./AskMark"
import { CrewStartBody } from "./CrewStart"
import { SwitchAskBody } from "./SwitchAsk"
import { startHead } from "../thread/crew"
import { ProposedPlan } from "../entries/parts/ProposedPlan"
import {
  answersOf,
  beforeLine,
  choiceAt,
  answeredOf,
  headline,
  holdsOf,
  leadOf,
  plain,
  type Press,
  waitsFor,
  wordsOf,
} from "./asking"
import type { Values } from "./form"
import {
  KeyHint,
  KeysReach,
  QuestionForm,
  useKeyOf,
  Words,
} from "./QuestionForm"
import { kept } from "../thread/kept"
import { PostBlock, PostedLine } from "./Posting"
import { type Asked, byHarness, type QuestionBody } from "../thread/asks"

/** How a Question is answered: with one of its choices, what its form
 * holds, and whether it is posted on the Question's page (#4297). */
export type Answer = (choice: string, values?: Values, post?: boolean) => void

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
  project,
  card,
  askedAt,
  agent,
  task,
}: {
  question: QuestionBody
  /** Its entry, where its answer's post says how it went (#4297). */
  item?: ItemId
  /** Its Project, where it is not the Thread's: a pointed Question's. */
  project?: ProjectId
  card?: React.ReactNode
  /** When it was asked, which its line says opened. */
  askedAt?: number
  /** Who it asked for, which its line says opened: "Claude". */
  agent?: string
  /** The Task that asked, where it stands in another's chat (#3493). */
  task?: string
}) {
  const answers = question.state === "open" ? card : undefined
  const { posted, on } = question
  const line = answers ? undefined : question.state === "open" ? (
    <WaitingLine title={waitsFor(question)} />
  ) : (
    <div className="flex flex-col gap-1">
      <AnsweredLine
        answered={answeredOf(question)}
        about={question.about ? leadOf(question.about) : question.note}
        askedAt={askedAt}
        answeredAt={question.answered_at}
        answeredBy={question.answered_by}
        agent={agent}
        task={task}
      />
      {item && posted && on && (
        <PostedLine
          key={posted.state === "not_posted" ? posted.attempt : posted.state}
          item={item}
          project={project}
          page={on}
          posted={posted}
          answeredBy={question.answered_by}
        />
      )}
    </div>
  )
  if (question.plan === undefined) return answers ?? line
  return (
    <div className="flex flex-col gap-3">
      <ProposedPlan text={question.plan}>{line}</ProposedPlan>
      {answers}
    </div>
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
 * in the chat where it was asked (`inChat`, ADR 0199), or docked on the
 * composer (ADR 0058, decision 6), where it folds to one line and opens
 * again. Esc says no and Enter gives the main answer from anywhere in the
 * Pane, by way of `keys`; 1–9 pick a choice from within the card. A form
 * asks one field at a time. A sub-agent's names who
 * asks: "Reviewer asks · 2m" (ADR 0103, decision 28). An App's has its
 * quiet line under what it asks: what each answer means. One an Agent
 * asked with Banda's `ask` says what it is about under its title, and
 * marks the answer its Agent would choose (ADR 0191).
 */
export function QuestionCard({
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
  inChat = false,
  escStops,
}: {
  /** The engine of its Task's machine, which reads a move's limits and
   * what was decided before. */
  engine: Engine
  /** Its Task's Project, where what was decided before is read. */
  project: ProjectId
  item: Asked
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
  /** It stands in the chat, not docked on the composer. */
  inChat?: boolean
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
    private: isPrivate,
  } = item.body
  const [folded, setFolded] = useState(false)
  // An Agent's own Question on a page can post its answer there, off as
  // each comes (#4297; Roma's words of 2026-12-21).
  const posts = on !== undefined && kept(item.body) && form !== undefined
  const [posting, setPosting] = useState(false)
  const post = posts && posting
  const answerPosted: Answer = (choice, values) =>
    onAnswer(choice, values, post)
  const now = useNow(MINUTE, inChat)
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
  const formEnter = useRef<() => boolean>(null)
  useImperativeHandle(keys, () => (answer) => {
    if (folded) return false
    if (answer === "main" && form) return formEnter.current?.() ?? false
    const choice = answer === "decline" ? answers.decline : answers.main
    if (!choice) return false
    if (!answering) onAnswer(choice.id)
    return true
  })
  const pick = (event: React.KeyboardEvent) => {
    if (typing(event.target) || modded(event) || folded) return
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
  const who = asker ?? (inChat && byHarness(item.body) ? shortName : undefined)
  const card = (
    <Docked
      label={headline(title)}
      className={cn(
        "flex flex-col [border-color:color-mix(in_srgb,var(--attention)_40%,var(--border))] px-4 pt-2.5 pb-3 *:shrink-0",
        inChat
          ? // A row of the line over the composer led to it: lit a moment.
            "rounded-tile outline-2 -outline-offset-2 outline-transparent transition-[outline-color] duration-500 in-data-marked:outline-attention motion-reduce:transition-none"
          : "overflow-y-auto"
      )}
      onKeyDown={pick}
    >
      <div className="flex h-6 items-center gap-2">
        {start ? (
          <span className="shrink-0 text-meta font-semibold text-attention">
            {startHead(shortName)}
          </span>
        ) : who ? (
          <span className="flex min-w-0 items-center gap-1.5 text-meta font-semibold text-attention">
            <AskMark other={asker !== undefined} />
            <span className="truncate">{`${who} asks · ${short(item.at, inChat ? now : undefined)}`}</span>
          </span>
        ) : (
          <span className="flex shrink-0 items-center gap-1.5 text-meta text-attention">
            <AskMark />
            Needs you
          </span>
        )}
        {folded && (
          <span className="min-w-0 truncate font-[550]">
            {start ? start.title : words}
          </span>
        )}
        {!inChat && (
          <Button
            size="icon-xs"
            variant="ghost"
            // Quiet open or folded: not the pressed look of a menu's button.
            className="-mr-1.5 ml-auto text-muted-foreground aria-expanded:bg-transparent aria-expanded:text-muted-foreground"
            aria-expanded={!folded}
            aria-label={folded ? "Show the question" : "Fold the question"}
            onClick={() => setFolded(!folded)}
          >
            {folded ? <ChevronUpIcon /> : <ChevronDownIcon />}
          </Button>
        )}
      </div>
      {!folded && start && (
        <CrewStartBody
          start={start}
          choices={choices}
          answering={answering}
          onAnswer={onAnswer}
        />
      )}
      {!folded && !start && (
        <>
          {form ? (
            <Words className="mt-0.5 max-h-64 shrink-0 overflow-y-auto font-[550]">
              {title}
            </Words>
          ) : (
            !(asker && detail === words) && (
              <p className="mt-0.5 text-ui font-[550] wrap-break-word">
                {words}
              </p>
            )
          )}
          {note && (
            <p className="mt-1 text-meta wrap-break-word text-muted-foreground">
              {note}
            </p>
          )}
          {before && (
            <p className="mt-1 truncate text-meta text-muted-foreground">
              {beforeLine(before)}
            </p>
          )}
          {told && <About>{told}</About>}
          {detail && (
            <pre className="mt-2 max-h-32 overflow-auto rounded-control bg-raised px-3 py-2 font-mono text-code break-all whitespace-pre-wrap">
              {detail}
            </pre>
          )}
          <div className="mt-3">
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
                escStops={escStops}
                choices={choices}
                pickLabel={kept(item.body) ? `${shortName}'s pick` : undefined}
                answering={answering}
                onAnswer={answerPosted}
                enter={formEnter}
                over={
                  posts && on
                    ? (values) => (
                        <PostBlock
                          page={on}
                          isPrivate={isPrivate}
                          on={posting}
                          onSwitch={setPosting}
                          title={title}
                          form={form}
                          values={values}
                          disabled={answering}
                        />
                      )
                    : undefined
                }
                sends={post ? "Answer and post" : undefined}
              />
            ) : (
              <Answers
                choices={choices}
                answering={answering}
                onAnswer={onAnswer}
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

/** What a Question is about, in its asker's words (ADR 0191): its first
 * words in two lines as it comes, and the whole of it in place on a
 * press, drawn as a reply is. The answers stay in sight under it. */
function About({ children }: { children: string }) {
  const [open, setOpen] = useState(false)
  const [lead, holds] = useMemo(
    () => [leadOf(children), holdsOf(children)],
    [children]
  )
  return (
    <div className="mt-1 flex flex-col items-start gap-1">
      {open ? (
        <Words className="max-h-64 w-full overflow-y-auto">{children}</Words>
      ) : (
        <p className="line-clamp-2 text-ui wrap-break-word text-muted-foreground">
          {lead}
        </p>
      )}
      <Button
        size="xs"
        variant="ghost"
        className="-ml-1.5 text-muted-foreground"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {open ? <ChevronDownIcon /> : <ChevronRightIcon />}
        {open
          ? "Show less"
          : holds.length > 0
            ? `Show all: ${holds.join(", ")}`
            : "Show all"}
      </Button>
    </div>
  )
}

/** A Question's answers as Codex and Claude Code lay a permission out:
 * the one that says no on the left with Esc, the main one last with ⏎, the
 * ones the Harness keeps for next time under More. Each also takes its
 * number, in the Harness's order. */
function Answers({
  choices,
  answering,
  onAnswer,
}: {
  choices: Choice[]
  answering: boolean
  onAnswer: Answer
}) {
  const keyOf = useKeyOf()
  const { decline, main, others, kept } = answersOf(choices)
  const number = (choice: Choice) => String(choices.indexOf(choice) + 1)
  return (
    <div className="flex flex-wrap items-center gap-2">
      {decline && (
        <Button
          size="sm"
          variant="outline"
          className="pr-1.5"
          aria-keyshortcuts={keyOf("Escape")}
          disabled={answering}
          onClick={() => onAnswer(decline.id)}
        >
          {plain(decline.name)}
          <KeyHint>Esc</KeyHint>
        </Button>
      )}
      <span className="flex-1" />
      {others.map((choice) => (
        <Button
          key={choice.id}
          size="sm"
          variant="outline"
          className="pr-1.5"
          aria-keyshortcuts={keyOf(number(choice))}
          disabled={answering}
          onClick={() => onAnswer(choice.id)}
        >
          {plain(choice.name)}
          <KeyHint>{number(choice)}</KeyHint>
        </Button>
      ))}
      {kept.length > 0 && (
        <DropdownMenu>
          <DropdownMenuTrigger
            disabled={answering}
            render={
              <Button
                size="sm"
                variant="ghost"
                className="text-muted-foreground"
              >
                More
                <ChevronDownIcon data-icon="inline-end" />
              </Button>
            }
          />
          <DropdownMenuContent align="end">
            {kept.map((choice) => (
              <DropdownMenuItem
                key={choice.id}
                onClick={() => onAnswer(choice.id)}
              >
                {plain(choice.name)}
                <DropdownMenuShortcut className="pointer-coarse:hidden">
                  {number(choice)}
                </DropdownMenuShortcut>
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
      {main && (
        <Button
          size="sm"
          className="pr-1.5"
          aria-keyshortcuts={keyOf("Enter")}
          disabled={answering}
          onClick={() => onAnswer(main.id)}
        >
          {plain(main.name)}
          <KeyHint>⏎</KeyHint>
        </Button>
      )}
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
  // Holding Enter to reveal a Question must never answer it too.
  if (event.key === "Enter" && event.repeat) return undefined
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
