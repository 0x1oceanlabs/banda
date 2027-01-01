import {
  useId,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import type {
  Choice,
  Field as FormField,
  Input as FieldInput,
  OptionChoice,
} from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { Checkbox } from "@banda/ui/components/checkbox"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldLabel,
} from "@banda/ui/components/field"
import { Input } from "@banda/ui/components/input"
import { Textarea } from "@banda/ui/components/textarea"
import { Markdown } from "@banda/ui/components/markdown"
import {
  Questionnaire,
  QuestionnaireChoice,
  QuestionnaireChoiceDescription,
  QuestionnaireChoices,
  QuestionnaireDescription,
  QuestionnaireInput,
  QuestionnaireItem,
  QuestionnaireTitle,
} from "@banda/ui/components/questionnaire"
import { useHold } from "@banda/ui/hooks/use-hold"
import { placeIn } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import { CheckIcon, Undo2Icon } from "lucide-react"
import { PartTables } from "../table/look"
import type { Owner, Part } from "../table/parts"
import {
  answered,
  asked,
  type Asks,
  asksOf,
  type Draft,
  draftOf,
  filled,
  pickIn,
  problem,
  ready,
  saysNothing,
  takesDraft,
  type Values,
  writeOwn,
} from "./form"
import { useAnswerDraft, type Discussion } from "../thread/Outcome"
import { answersOf, isPicture } from "./asking"
import { Foot, FootButton } from "./Foot"

/** A form as filled in, and what a reply put into it goes back to. */
type Filled = {
  draft: Draft
  undo?: { before: Draft; page: number; reply: string }
}

/** The page of a number that marks nothing till Enter asks it to. */
const UNMARKED = -1

/** What the keys outside a form do to it. */
export type FormKeys = {
  /** What Enter does from outside it: whether it did. */
  enter: () => boolean
  /** Whether a number in the message box marks an answer of it. */
  marked: boolean
  /** Whether a number may mark what stands at `place`. */
  has: (place: number) => boolean
  /** Gives the one it marks, or marks it. */
  giveMarked: () => void
  /** Goes to the Person's own words, if `place` is theirs: whether it
   * did. */
  toWords?: (place: number) => boolean
}

/** A Question that asks for a form, as shadcn's Questionnaire asks (ADR
 * 0010, decision 5; #1513): one question at a time, its choices as plates
 * that keys 1–9 pick, and the words that answer it in the Person's own as
 * the last plate. A pick moves on to the next question. One question of one
 * choice is answered by its pick, with no Submit. Choices that say what
 * they look like show it beside them, the one the pointer or the focus is
 * on, else the one picked: there a pick is a look, and Submit answers
 * (#2361). Several have a step each, over the question, that goes to it.
 * The answer that says
 * no, with Esc, skips the form; the main one, with Enter, submits what was
 * filled in; any other skips it. A choice that comes picked is a look
 * too. Only the Agent's own Question marks it as recommended (ADR 0191). */
export function QuestionForm({
  title,
  discussion,
  form,
  choices,
  agentAsk,
  escStops,
  mark,
  onUnmark,
  answering,
  onAnswer,
  enter,
  children,
}: {
  form: FormField[]
  /** The Question's own title, over the form. */
  title: string
  choices: Choice[]
  discussion?: Discussion
  /** A Question asked with Banda's ask (ADR 0191). */
  agentAsk?: boolean
  /** Skip stays clickable while Esc belongs to the running turn. */
  escStops?: boolean
  /** The place of the answer a number in the message box marks, -1 for
   * none; and how to take that number, as another answer is given. */
  mark: number
  onUnmark: () => void
  answering: boolean
  onAnswer: (choice: string, values?: Values) => void
  /** Gets what the keys outside the form do to it. */
  enter?: React.Ref<FormKeys>
  /** What the card says under the title: what it is about. */
  children?: React.ReactNode
}) {
  const [untouched] = useState(() => draftOf(form))
  // Keep one undo until the Person edits the form. It restores the
  // previous pick too, which the inserted words may have cleared.
  const [{ draft: filledIn, undo }, setFilled] = useState<Filled>({
    draft: untouched,
  })
  // Answers picked and not sent are nowhere but here.
  useHold(filledIn !== untouched)
  const [page, setPage] = useState(0)
  // Its fields ask, each in the title's place, or its own title does.
  const asks = saysNothing(title)
  const shown = useMemo(() => asked(form), [form])
  const field = shown[page]
  // A number is of the question it was written on: one that marks nothing
  // there marks nothing on the next.
  const [written, setWritten] = useState({ mark, page })
  if (written.mark !== mark) setWritten({ mark, page })
  const options =
    field?.input.kind === "choice" || field?.input.kind === "choices"
      ? field.input.choices
      : []
  const count = options.length
  const marked = written.page === page ? options[mark]?.value : undefined
  // A mark is a pick not given yet: the card shows it, and what is done
  // next in the card goes on from there.
  const draft =
    field && marked !== undefined ? pickIn(filledIn, field, marked) : filledIn
  const edit = (draft: Draft) => {
    if (marked !== undefined) onUnmark()
    setFilled({ draft })
  }
  // What shows picked stays so, by its number too.
  const keepMark = () => {
    if (marked !== undefined) edit(draft)
  }
  const goTo = (page: number) => {
    keepMark()
    setPage(page)
  }
  const values = filled(form, draft)
  const complete = ready(form, draft)
  const pages = shown.length
  const last = page >= pages - 1
  const { decline, main, others, kept } = answersOf(choices)
  // One question of one choice: its pick is the answer. With previews,
  // or with one picked as it comes, a pick is a look, and the main answer
  // chooses.
  const looks =
    field?.input.kind === "choice" &&
    (field.input.default !== undefined ||
      field.input.choices.some((choice) => choice.preview))
  const picked =
    pages === 1 &&
    field?.input.kind === "choice" &&
    !looks &&
    main !== undefined &&
    others.length === 0 &&
    kept.length === 0
  const own = field?.other !== undefined && values[field.other] !== undefined
  const submit = (draftNow: Draft) => {
    if (answering || !main || !ready(form, draftNow)) return false
    onAnswer(main.id, filled(form, draftNow))
    return true
  }
  // Whether it goes on from the question shown: from the last, as the
  // whole form can go; from another, answered or one that need not be.
  const goes = last ? complete : !field?.required || answered(field, values)
  // Next, or on the last question the main answer.
  const onward = () => {
    if (answering) return true
    keepMark()
    if (!goes) return false
    if (!last) setPage(page + 1)
    else if (!submit(draft)) return false
    return true
  }
  const box = useRef<HTMLDivElement>(null)
  // The place after the choices is the own words', which the
  // Questionnaire gives no key.
  const toWords = (place: number) => {
    if (answering || field?.other === undefined || place !== count) return false
    const words = box.current?.querySelector<HTMLElement>(
      "fieldset[data-active] [data-slot=questionnaire-input]"
    )
    words?.focus()
    return !!words
  }
  // The next question takes the focus as it comes, where a number answers
  // at once. From the message box the numbers go on as they began.
  const stays = useRef<Element>(null)
  useLayoutEffect(() => {
    if (stays.current instanceof HTMLElement) stays.current.focus()
    stays.current = null
  }, [page])
  useImperativeHandle(enter, () => ({
    enter: onward,
    giveMarked: () => {
      if (toWords(mark)) return onUnmark()
      // Written on another question of the form, it is marked first.
      if (marked === undefined) return setWritten({ mark, page })
      if (!answering && !last && goes) stays.current = document.activeElement
      // One that cannot go yet, as the first of two to tick, is ticked.
      onward()
    },
    has: (place) => place >= 0 && place < count + (field?.other ? 1 : 0),
    marked: marked !== undefined,
    toWords,
  }))
  // A pick of one choice moves on; of the only question, it answers.
  // Of choices with previews it is a look, and stays; of several, a tick.
  const pick = (at: FormField, value: string) => {
    const next = pickIn(draft, at, value)
    edit(next)
    if (at.input.kind === "choices") return
    if (picked) submit(next)
    else if (!last && !looks) setPage(page + 1)
  }
  const writer = useMemo(() => {
    const target = shown[page]
    if (answering || !takesDraft(form, target)) return undefined
    return {
      field: page + 1,
      append: (text: string, reply: string) => {
        // The words that come show, over a mark: one more Enter marks.
        setWritten(({ mark }) => ({ mark, page: UNMARKED }))
        setFilled(({ draft }) => ({
          draft: writeOwn(draft, target, text, true),
          undo: { before: draft, page, reply },
        }))
      },
    }
  }, [answering, form, shown, page])
  const added = undo?.page === page ? undo : undefined
  useAnswerDraft(discussion, writer, added?.reply)
  // The key after the choices goes to the own words; Enter in a field of
  // text moves on, as in a form, or in the own words sends them. Its
  // choices take theirs.
  const keys = (event: React.KeyboardEvent<HTMLElement>) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    if (event.nativeEvent.isComposing) return
    const target = event.target
    // What it says, a link or a button there, keeps its keys.
    if (
      target instanceof Element &&
      target.closest("[data-slot=question-says], [data-asks]")
    )
      return
    const typing =
      target instanceof HTMLTextAreaElement ||
      (target instanceof HTMLInputElement &&
        !["checkbox", "radio"].includes(target.type))
    if (!typing && toWords(placeIn(event.key))) {
      event.preventDefault()
      event.stopPropagation()
      return
    }
    if (event.key !== "Enter" || !typing) return
    event.preventDefault()
    event.stopPropagation()
    onward()
  }
  return (
    <div ref={box} onKeyDownCapture={keys}>
      <Questionnaire
        item={field?.id}
        onItemChange={(name) => {
          const at = shown.findIndex((f) => f.id === name)
          if (at >= 0) goTo(at)
        }}
        shortcuts="numbers"
        // The rooms between its parts are the card's, each its own.
        className="gap-0"
        onSubmit={(event) => {
          event.preventDefault()
          onward()
        }}
      >
        {pages > 1 && (
          <Steps
            title={title}
            fields={shown}
            page={page}
            values={values}
            disabled={answering}
            onPage={goTo}
          />
        )}
        {!asks && <AskTitle>{title}</AskTitle>}
        {children && (
          // A link or a button there keeps its keys: with the focus on it
          // none is the form's, which would send an answer.
          <div
            data-slot="question-says"
            className="flex flex-col"
            onKeyDown={(event) => {
              const { altKey, ctrlKey, metaKey, key } = event
              const bare = !altKey && !ctrlKey && !metaKey
              if (key === "Enter" || (bare && /^([1-9]|Arrow.*)$/.test(key)))
                event.stopPropagation()
            }}
          >
            {children}
          </div>
        )}
        {shown.map((at) => (
          <QuestionnaireItem
            key={at.id}
            name={at.id}
            required={at.required}
            multiple={at.input.kind === "choices"}
            disabled={answering}
            className={asks ? "mt-2" : "mt-3"}
          >
            <Asking field={at} says={asksOf(title, at)} />
            <FormInput
              field={at}
              grows={!!discussion && takesDraft(form, at)}
              draft={draft}
              marked={at === field ? marked : undefined}
              agentAsk={agentAsk}
              disabled={answering}
              onChange={(value) => edit({ ...draft, [at.id]: value })}
              onPick={(value) => pick(at, value)}
              onWrite={(text) => edit(writeOwn(draft, at, text))}
            />
          </QuestionnaireItem>
        ))}
        {added && (
          <div className="mt-2 flex items-center gap-1 text-meta text-muted-foreground">
            <CheckIcon className="size-3.5" />
            <span role="status">Draft added</span>
            <Button
              className="ml-auto"
              size="xs"
              variant="ghost"
              type="button"
              disabled={answering}
              onClick={() => edit(added.before)}
            >
              <Undo2Icon />
              Undo
            </Button>
          </div>
        )}
        <div className="mt-4">
          <Foot
            decline={decline}
            escStops={escStops}
            others={last ? others : []}
            kept={last ? kept : []}
            main={
              !last || (main && (!picked || own || marked !== undefined))
                ? {
                    name: last ? (main?.name ?? "") : "Next",
                    off: !goes,
                    onClick: onward,
                  }
                : undefined
            }
            answering={answering}
            onAnswer={(choice) =>
              choice.allows ? onAnswer(choice.id, values) : onAnswer(choice.id)
            }
          >
            {page > 0 && (
              <FootButton disabled={answering} onClick={() => goTo(page - 1)}>
                Previous
              </FootButton>
            )}
          </Foot>
        </div>
      </Questionnaire>
    </div>
  )
}

/** The questions as steps, each by its short name, a tick on those
 * answered; a step goes to its question. */
function Steps({
  title,
  fields,
  page,
  values,
  disabled,
  onPage,
}: {
  title: string
  fields: FormField[]
  page: number
  values: Values
  disabled: boolean
  onPage: (page: number) => void
}) {
  return (
    <nav aria-label="Questions" className="mt-2 flex flex-wrap gap-px">
      {fields.map((field, at) => {
        const done = answered(field, values)
        const { name, question } = asksOf(title, field)
        return (
          <button
            key={field.id}
            type="button"
            disabled={disabled}
            aria-current={at === page ? "step" : undefined}
            onClick={() => onPage(at)}
            className={cn(
              "inline-flex h-6 items-center gap-1 rounded-small px-2 text-meta whitespace-nowrap text-muted-foreground transition-colors outline-none hover:bg-foreground/5 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50",
              at === page && "bg-foreground/8 text-foreground"
            )}
          >
            {done ? (
              <CheckIcon aria-label="Answered" className="size-3" />
            ) : (
              <span className="tabular-nums">{at + 1}</span>
            )}
            <span className="max-w-48 truncate">{name || question}</span>
          </button>
        )
      })}
    </nav>
  )
}

/** The one line a Question's card asks in, whatever its form. */
export const TITLE = "text-ui font-semibold text-balance wrap-break-word"

/** A form's title over its card, as its Agent wrote it. */
export function AskTitle({ children }: { children: string }) {
  return (
    <Words
      part="title"
      className={cn(TITLE, "mt-2 max-h-64 shrink-0 overflow-y-auto")}
    >
      {children}
    </Words>
  )
}

/** What a question asks, where the form's own title does not (`asksOf`):
 * the card's title. Else its name, unless that title says it. */
function Asking({
  field,
  says: { question, name, said, help },
}: {
  field: FormField
  says: Asks
}) {
  const words = (text: string) =>
    text === field.description?.trim() ? (
      <Words part="description" owner={field}>
        {text}
      </Words>
    ) : (
      text
    )
  if (field.input.kind === "toggle") return null
  return (
    <>
      {(question || name) && (
        <QuestionnaireTitle
          // A legend takes none of its box's gap: its room is its own.
          className={
            question
              ? cn(TITLE, "mb-3")
              : said
                ? "sr-only"
                : "mb-1 text-meta font-normal text-muted-foreground"
          }
        >
          {question && name && <span className="sr-only">{name}</span>}
          {question ? words(question) : name}
        </QuestionnaireTitle>
      )}
      {help && (
        <QuestionnaireDescription className="mt-0" render={<div />}>
          {words(help)}
        </QuestionnaireDescription>
      )}
    </>
  )
}

/** What a Question says in its Agent's words, drawn as a reply is
 * (#2361), in the card's size; a picture stays small, and a click shows
 * it whole. */
export function Words({
  part,
  owner,
  children,
  className,
}: {
  part: Part
  owner?: Owner
  children: string
  className?: string
}) {
  return (
    // A picture opened whole is the picture's: its keys pick no choice.
    <div
      className="contents"
      data-asks={part}
      onKeyDown={(event) => event.stopPropagation()}
    >
      <PartTables part={part} owner={owner}>
        <Markdown
          className={cn(
            "select-text",
            // What it is about reads as a reply does, in its own size.
            part === "about"
              ? "space-y-3 [&_img]:border"
              : "space-y-2 text-ui! [&_img]:max-h-44",
            className
          )}
        >
          {children}
        </Markdown>
      </PartTables>
    </div>
  )
}

/** The Agent's recommendation stays with its choice as the Person picks another. */
export function ChoiceName({
  name,
  recommended,
}: {
  name: string
  recommended?: boolean
}) {
  return (
    <span className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5 wrap-anywhere">
      <span className="min-w-0">{name}</span>
      {recommended && (
        <span className="text-meta font-normal whitespace-nowrap text-muted-foreground">
          Recommended
        </span>
      )}
    </span>
  )
}

function FormInput({
  field,
  grows,
  draft,
  marked,
  agentAsk,
  disabled,
  onChange,
  onPick,
  onWrite,
}: {
  field: FormField
  grows: boolean
  draft: Draft
  /** The choice a number in the message box marks. */
  marked?: string
  agentAsk?: boolean
  disabled: boolean
  onChange: (value: Draft[string]) => void
  onPick: (value: string) => void
  onWrite: (text: string) => void
}) {
  const { title, description, required, secret, input, other } = field
  const value = draft[field.id]
  const id = useId()
  // The choice the Person looks at: the pointer's or the focus's.
  const [looked, setLooked] = useState<string>()
  const wrong = problem(field, value)
  const error = wrong && <FieldError id={`${id}-wrong`}>{wrong}</FieldError>
  switch (input.kind) {
    case "text":
    case "number": {
      const props = {
        id,
        "aria-label": title,
        "aria-invalid": wrong !== undefined,
        "aria-describedby": wrong ? `${id}-wrong` : undefined,
        value: String(value),
        disabled,
        required,
        onChange: (
          event: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>
        ) => onChange(event.target.value),
      }
      return (
        <Field data-invalid={wrong !== undefined}>
          {grows ? (
            <Textarea
              {...props}
              rows={1}
              className="max-h-28 min-h-8 resize-none py-1"
            />
          ) : (
            <Input
              {...props}
              type={secret ? "password" : typed(input)}
              {...(input.kind === "number" && {
                min: input.minimum,
                max: input.maximum,
                step: input.integer ? 1 : "any",
              })}
            />
          )}
          {error}
        </Field>
      )
    }
    case "choice":
    case "choices": {
      const many = input.kind === "choices"
      const picks = Array.isArray(value) ? value : []
      const words = other === undefined ? undefined : draft[other]
      // What the choice looked at looks like, or else the one picked,
      // or else the first: of those, the first that says.
      const checked = (choice: OptionChoice) =>
        many ? picks.includes(choice.value) : value === choice.value
      const preview = [
        input.choices.find((choice) => choice.value === looked),
        input.choices.find(checked),
        ...input.choices,
      ].find((choice) => choice?.preview)
      // The one shown is of another answer than the Person is at.
      const elsewhere =
        !!words ||
        (preview !== undefined &&
          !checked(preview) &&
          preview.value !== looked &&
          (looked !== undefined || input.choices.some(checked)))
      const choices = (
        <QuestionnaireChoices className={preview && "content-start"}>
          {input.choices.map((choice) => (
            <QuestionnaireChoice
              key={choice.value}
              value={choice.value}
              checked={checked(choice)}
              disabled={disabled}
              // The row whose preview shows, where none is picked or under
              // the hand.
              className={
                choice.preview && choice === preview ? "bg-foreground/5" : ""
              }
              onChange={() => onPick(choice.value)}
              // One that is checked says no change: one a number marks is
              // picked by a press too.
              onClick={({ target }) => {
                if (
                  !many &&
                  marked === choice.value &&
                  target instanceof HTMLInputElement
                )
                  onPick(choice.value)
              }}
              onPointerEnter={() => setLooked(choice.value)}
              onFocus={() => setLooked(choice.value)}
            >
              {agentAsk ? (
                <span className="font-medium">
                  <ChoiceName
                    name={choice.name}
                    recommended={!many && input.default === choice.value}
                  />
                </span>
              ) : (
                <span className="font-medium">{choice.name}</span>
              )}
              {choice.description && (
                <QuestionnaireChoiceDescription className="mt-0.5">
                  <Words
                    part="description"
                    owner={choice}
                    className="text-meta!"
                  >
                    {choice.description}
                  </Words>
                </QuestionnaireChoiceDescription>
              )}
            </QuestionnaireChoice>
          ))}
          {other !== undefined && (
            <QuestionnaireInput
              render={grows ? <textarea rows={1} /> : undefined}
              className={
                grows
                  ? "field-sizing-content h-auto max-h-28 min-h-9 resize-none py-1.75"
                  : undefined
              }
              aria-label="In your own words"
              placeholder={agentAsk ? "Your own answer…" : "Something else…"}
              shortcut={
                input.choices.length < 9
                  ? String(input.choices.length + 1)
                  : undefined
              }
              value={typeof words === "string" ? words : ""}
              disabled={disabled}
              onChange={(event) => onWrite(event.target.value)}
            />
          )}
        </QuestionnaireChoices>
      )
      if (!preview)
        return (
          <>
            {choices}
            {error}
          </>
        )
      // A look ends as the pointer and the focus leave: what shows then
      // is what Submit sends.
      return (
        <>
          <div
            className="@container"
            onPointerLeave={() => setLooked(undefined)}
            onBlur={(event) => {
              if (!event.currentTarget.contains(event.relatedTarget))
                setLooked(undefined)
            }}
          >
            <div className="grid gap-3 @md:grid-cols-[minmax(0,5fr)_minmax(0,6fr)]">
              {choices}
              {/* Each is drawn once, so a picture loads once, and at one
                  height: a look at another must not move the choices from
                  under the pointer. */}
              {input.choices.map(
                (choice) =>
                  choice.preview && (
                    <Preview
                      key={choice.value}
                      choice={choice}
                      hidden={choice !== preview}
                      beside
                      named={elsewhere}
                    />
                  )
              )}
            </div>
          </div>
          {error}
        </>
      )
    }
    case "toggle":
      return (
        <Field orientation="horizontal">
          <Checkbox
            id={id}
            checked={value === true}
            disabled={disabled}
            onCheckedChange={(on) => onChange(on)}
          />
          <FieldContent>
            <FieldLabel htmlFor={id} className="font-normal">
              {title}
            </FieldLabel>
            {description && <FieldDescription>{description}</FieldDescription>}
          </FieldContent>
        </Field>
      )
  }
}

/** What a choice looks like, beside the choices, or under them where the
 * card is narrow, in one edge (#2361). A picture is shown whole in the
 * room there is; words longer than it scroll. The row it is of has a
 * fill, so it says its name only where another is picked. */
export function Preview({
  choice,
  beside,
  named,
  hidden,
}: {
  choice: OptionChoice
  /** Beside the choices: as high as they are. Else as high as it needs. */
  beside?: boolean
  /** Says whose it is, where the Person is at another answer. */
  named?: boolean
  hidden?: boolean
}) {
  const preview = choice.preview ?? ""
  const picture = isPicture(preview)
  return (
    <section
      aria-label={`Preview of ${choice.name}`}
      hidden={hidden}
      className={cn(
        // The card's fill, on the chat too: a table's head has it.
        "relative min-w-0 overflow-hidden rounded-control border border-foreground/12 bg-block",
        (beside || picture) && "min-h-46",
        beside && "@md:min-h-54"
      )}
    >
      <div
        // It scrolls by its own keys, which pick no choice.
        data-slot="question-says"
        onKeyDown={(event) => event.stopPropagation()}
        data-one-picture={picture || undefined}
        className={cn(
          "overflow-y-auto p-3",
          // Its name lies under the last line, not over it.
          named && "pb-10",
          beside || picture ? "absolute inset-0" : "max-h-80"
        )}
      >
        <Words part="preview" owner={choice}>
          {preview}
        </Words>
      </div>
      {named && (
        <span className="pointer-events-none absolute bottom-2 left-2 z-float max-w-[calc(100%-1rem)] truncate rounded-small bg-popover px-2 py-1 text-meta">
          {choice.name}
        </span>
      )}
    </section>
  )
}

/** The kind of box text goes in, from what the Harness says it takes. */
function typed(input: FieldInput): string {
  if (input.kind !== "text") return input.kind
  switch (input.format) {
    case "email":
      return "email"
    case "uri":
      return "url"
    case "date":
      return "date"
    case "date_time":
      return "datetime-local"
    default:
      return "text"
  }
}
