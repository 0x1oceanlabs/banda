import {
  createContext,
  useContext,
  useId,
  useImperativeHandle,
  useMemo,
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
import { Kbd } from "@banda/ui/components/kbd"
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
import { cn } from "@banda/ui/lib/utils"
import { CheckIcon, CornerDownLeftIcon, Undo2Icon } from "lucide-react"
import { PartTables } from "../table/look"
import type { Owner, Part } from "../table/parts"
import {
  answered,
  asked,
  type Draft,
  draftOf,
  filled,
  problem,
  ready,
  takesDraft,
  type Values,
  writeOwn,
} from "./form"
import { useAnswerDraft, type Discussion } from "../thread/Outcome"
import { answersOf } from "./asking"

/** A Question that asks for a form, as shadcn's Questionnaire asks (ADR
 * 0010, decision 5; #1513): one question at a time, its choices as rows
 * that keys 1–9 pick, and the words that answer it in the Person's own as
 * the last row. A pick moves on to the next question. One question of one
 * choice is answered by its pick, with no Submit. Choices that say what
 * they look like show it beside them, the one the pointer or the focus is
 * on, else the one picked: there a pick is a look, and Submit answers
 * (#2361). Several have a step each,
 * named by the Harness's title, that goes back to it. The answer that says
 * no, with Esc, skips the form; the main one, with Enter, submits what was
 * filled in; any other skips it. A choice that comes picked is a look
 * too. Only the Agent's own Question marks it as recommended (ADR 0191). */
export function QuestionForm({
  discussion,
  form,
  choices,
  agentAsk,
  escStops,
  answering,
  onAnswer,
  enter,
}: {
  form: FormField[]
  choices: Choice[]
  discussion?: Discussion
  /** A Question asked with Banda's ask (ADR 0191). */
  agentAsk?: boolean
  /** Skip stays clickable while Esc belongs to the running turn. */
  escStops?: boolean
  answering: boolean
  onAnswer: (choice: string, values?: Values) => void
  /** Gets what Enter does from outside the form: whether it did. */
  enter?: React.Ref<() => boolean>
}) {
  const keyOf = useKeyOf()
  const [untouched] = useState(() => draftOf(form))
  // Keep one undo until the Person edits the form. It restores the
  // previous pick too, which the inserted words may have cleared.
  const [{ draft, undo }, edit] = useState<{
    draft: Draft
    undo?: { before: Draft; page: number; reply: string }
  }>({ draft: untouched })
  // Answers picked and not sent are nowhere but here.
  useHold(draft !== untouched)
  const [page, setPage] = useState(0)
  const set = (changes: Draft) =>
    edit(({ draft }) => ({ draft: { ...draft, ...changes } }))
  const shown = useMemo(() => asked(form), [form])
  const values = filled(form, draft)
  const complete = ready(form, draft)
  const pages = shown.length
  const last = page >= pages - 1
  const field = shown[page]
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
    if (!goes) return false
    if (!last) setPage(page + 1)
    else if (!submit(draft)) return false
    return true
  }
  useImperativeHandle(enter, () => onward)
  // A pick of one choice moves on; of the only question, it answers.
  // Of choices with previews it is a look, and stays.
  const pick = (at: FormField, value: string) => {
    const changes: Draft = { [at.id]: value }
    // One of one choice: the own words were another answer, and go.
    if (at.other !== undefined) changes[at.other] = ""
    const next = { ...draft, ...changes }
    edit({ draft: next })
    if (picked) submit(next)
    else if (!last && !looks) setPage(page + 1)
  }
  const writer = useMemo(() => {
    const target = shown[page]
    if (answering || !takesDraft(form, target)) return undefined
    return {
      field: page + 1,
      append: (text: string, reply: string) =>
        edit(({ draft }) => ({
          draft: writeOwn(draft, target, text, true),
          undo: { before: draft, page, reply },
        })),
    }
  }, [answering, form, shown, page])
  const added = undo?.page === page ? undo : undefined
  useAnswerDraft(discussion, writer, added?.reply)
  // The key after the choices goes to the own words, which the
  // Questionnaire gives no key; Enter in a field of text moves on, as in a
  // form, or in the own words sends them. Its choices take theirs.
  const keys = (event: React.KeyboardEvent<HTMLElement>) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    if (event.nativeEvent.isComposing) return
    const target = event.target
    const typing =
      target instanceof HTMLTextAreaElement ||
      (target instanceof HTMLInputElement &&
        !["checkbox", "radio"].includes(target.type))
    const choices =
      field?.input.kind === "choice" || field?.input.kind === "choices"
        ? field.input.choices.length
        : 0
    if (
      !typing &&
      field?.other !== undefined &&
      choices < 9 &&
      event.key === String(choices + 1)
    ) {
      const words = event.currentTarget.querySelector<HTMLElement>(
        "fieldset[data-active] [data-slot=questionnaire-input]"
      )
      if (!words) return
      event.preventDefault()
      event.stopPropagation()
      words.focus()
      return
    }
    if (event.key !== "Enter" || !typing) return
    event.preventDefault()
    event.stopPropagation()
    onward()
  }
  return (
    <div onKeyDownCapture={keys}>
      <Questionnaire
        item={field?.id}
        onItemChange={(name) => {
          const at = shown.findIndex((f) => f.id === name)
          if (at >= 0) setPage(at)
        }}
        shortcuts="numbers"
        onSubmit={(event) => {
          event.preventDefault()
          onward()
        }}
      >
        {pages > 1 && (
          <Steps
            fields={shown}
            page={page}
            values={values}
            disabled={answering}
            onPage={setPage}
          />
        )}
        {shown.map((at) => (
          <QuestionnaireItem
            key={at.id}
            name={at.id}
            required={at.required}
            multiple={at.input.kind === "choices"}
            disabled={answering}
          >
            <Asks field={at} single={pages === 1} />
            <FormInput
              field={at}
              grows={!!discussion && takesDraft(form, at)}
              draft={draft}
              agentAsk={agentAsk}
              disabled={answering}
              onChange={(value) => set({ [at.id]: value })}
              onPick={(value) => pick(at, value)}
              onWrite={(text) =>
                edit(({ draft }) => ({ draft: writeOwn(draft, at, text) }))
              }
            />
          </QuestionnaireItem>
        ))}
        {added && (
          <div className="flex items-center gap-1.5 text-meta text-muted-foreground">
            <CheckIcon className="size-3.5" />
            <span role="status">Draft added</span>
            <Button
              className="ml-auto"
              size="xs"
              variant="ghost"
              type="button"
              disabled={answering}
              onClick={() => edit({ draft: added.before })}
            >
              <Undo2Icon />
              Undo
            </Button>
          </div>
        )}
        {/* One row at the card's foot: the way out at the left, the main
            one last at the right (#5716). */}
        <div className="flex flex-wrap items-center gap-2">
          {decline && (
            <Button
              type="button"
              variant="ghost"
              className="-ml-3 px-3 font-normal text-muted-foreground"
              aria-keyshortcuts={escStops ? undefined : keyOf("Escape")}
              disabled={answering}
              onClick={() => onAnswer(decline.id)}
            >
              {decline.name}
              {!escStops && <KeyHint>Esc</KeyHint>}
            </Button>
          )}
          <span className="flex-1" />
          {page > 0 && (
            <Button
              type="button"
              variant="ghost"
              className="font-normal text-muted-foreground"
              disabled={answering}
              onClick={() => setPage(page - 1)}
            >
              Previous
            </Button>
          )}
          {last &&
            [...others, ...kept].map((choice) => (
              <Button
                key={choice.id}
                type="button"
                variant="ghost"
                className="font-normal"
                disabled={answering}
                onClick={() =>
                  choice.allows
                    ? onAnswer(choice.id, values)
                    : onAnswer(choice.id)
                }
              >
                {choice.name}
              </Button>
            ))}
          {(!last || (main && (!picked || own))) && (
            <Button
              type="button"
              className="px-3 font-normal"
              aria-keyshortcuts={keyOf("Enter")}
              disabled={answering || !goes}
              onClick={onward}
            >
              {last ? main?.name : "Next"}
              <EnterHint />
            </Button>
          )}
        </div>
      </Questionnaire>
    </div>
  )
}

/** The questions as steps, each named by the Harness's title, a tick on
 * those answered; a step goes back to its question. */
function Steps({
  fields,
  page,
  values,
  disabled,
  onPage,
}: {
  fields: FormField[]
  page: number
  values: Values
  disabled: boolean
  onPage: (page: number) => void
}) {
  return (
    <nav aria-label="Questions" className="-mb-1 -ml-2 flex flex-wrap gap-0.5">
      {fields.map((field, at) => {
        const done = answered(field, values)
        return (
          <button
            key={field.id}
            type="button"
            disabled={disabled}
            aria-current={at === page ? "step" : undefined}
            onClick={() => onPage(at)}
            className={cn(
              "inline-flex h-6 items-center gap-1.5 rounded-small px-2 text-meta whitespace-nowrap text-muted-foreground transition-colors outline-none hover:bg-muted/60 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50",
              done && "text-foreground",
              at === page && "bg-raised font-medium text-foreground"
            )}
          >
            {done ? (
              <CheckIcon aria-label="Answered" className="size-3 text-added" />
            ) : (
              <span className="tabular-nums opacity-70">{at + 1}</span>
            )}
            {field.title}
          </button>
        )
      })}
    </nav>
  )
}

/** What a question asks. Of several, the Harness's title names its step
 * and its description asks; of one, the title is a label above what the
 * Question already asks in its words. */
function Asks({ field, single }: { field: FormField; single: boolean }) {
  const { title, description } = field
  if (field.input.kind === "toggle") return null
  // A field with no words of its own: the Question's title asks already.
  if (!title && !description) return null
  if (single || !description)
    return (
      <>
        <QuestionnaireTitle className="text-meta font-medium text-muted-foreground">
          {title}
        </QuestionnaireTitle>
        {description && (
          <QuestionnaireDescription
            className="mt-0 text-foreground"
            render={<div />}
          >
            <Words part="description" owner={field}>
              {description}
            </Words>
          </QuestionnaireDescription>
        )}
      </>
    )
  return (
    <QuestionnaireTitle>
      <Words part="description" owner={field}>
        {description}
      </Words>
    </QuestionnaireTitle>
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
    <div className="contents" onKeyDown={(event) => event.stopPropagation()}>
      <PartTables part={part} owner={owner}>
        <Markdown
          className={cn(
            "space-y-1.5 text-ui! select-text [&_img]:max-h-44",
            className
          )}
        >
          {children}
        </Markdown>
      </PartTables>
    </div>
  )
}

/** Whether the keys answer the Question these buttons are in: of several
 * in the chat one alone has them (ADR 0199). */
export const KeysReach = createContext(true)

/** What a button says of its key, for `aria-keyshortcuts`: nothing where
 * the keys answer another Question. */
export function useKeyOf(): (keys: string) => string | undefined {
  const reach = useContext(KeysReach)
  return (keys) => (reach ? keys : undefined)
}

/** The hint of Enter on a card's main button: its sign, as the mock
 * draws it (#5716). */
export function EnterHint() {
  return (
    <KeyHint>
      <CornerDownLeftIcon data-enter="" className="size-3.5" />
    </KeyHint>
  )
}

/** The key that gives an answer, on its button, as a quiet cap in the
 * button's own colour. Its button says it by {@link useKeyOf}. Where
 * the key would answer another Question it keeps its room and is not
 * seen, so no button moves as the keys go from one to the other. */
export function KeyHint({ children }: { children: React.ReactNode }) {
  const reach = useContext(KeysReach)
  return (
    <Kbd
      aria-hidden
      className={cn(
        // A hint of a key to press: none where a finger is the only
        // pointer, as on a phone, which has none (#4513).
        "h-4 min-w-0 border-0 bg-transparent px-0 text-meta font-normal text-current opacity-85 pointer-coarse:hidden",
        !reach && "invisible"
      )}
    >
      {children}
    </Kbd>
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
  agentAsk,
  disabled,
  onChange,
  onPick,
  onWrite,
}: {
  field: FormField
  grows: boolean
  draft: Draft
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
      const toggle = (choice: OptionChoice) =>
        onChange(
          picks.includes(choice.value)
            ? picks.filter((v) => v !== choice.value)
            : [...picks, choice.value]
        )
      // What the choice looked at looks like, or else the one picked,
      // or else the first: of those, the first that says.
      const checked = (choice: OptionChoice) =>
        many ? picks.includes(choice.value) : value === choice.value
      const preview = [
        input.choices.find((choice) => choice.value === looked),
        input.choices.find(checked),
        ...input.choices,
      ].find((choice) => choice?.preview)
      const choices = (
        <QuestionnaireChoices className={preview && "min-w-0 flex-[1_1_16rem]"}>
          {input.choices.map((choice) => (
            <QuestionnaireChoice
              key={choice.value}
              value={choice.value}
              checked={checked(choice)}
              disabled={disabled}
              onChange={() => (many ? toggle(choice) : onPick(choice.value))}
              onPointerEnter={() => setLooked(choice.value)}
              onFocus={() => setLooked(choice.value)}
            >
              {agentAsk ? (
                <span>
                  <ChoiceName
                    name={choice.name}
                    recommended={!many && input.default === choice.value}
                  />
                </span>
              ) : (
                <span>{choice.name}</span>
              )}
              {choice.description && (
                <QuestionnaireChoiceDescription>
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
                  ? "field-sizing-content h-auto max-h-28 min-h-8 resize-none py-1.5"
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
            className="flex flex-wrap items-start gap-3"
            onPointerLeave={() => setLooked(undefined)}
            onBlur={(event) => {
              if (!event.currentTarget.contains(event.relatedTarget))
                setLooked(undefined)
            }}
          >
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
                    className="h-64"
                  />
                )
            )}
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

/** What a choice looks like, beside the choices, or over them where the
 * card is narrow: its name, and its preview as a reply is drawn (#2361). */
export function Preview({
  choice,
  hidden,
  className,
}: {
  choice: OptionChoice
  hidden?: boolean
  className?: string
}) {
  return (
    <section
      aria-label={`Preview of ${choice.name}`}
      hidden={hidden}
      className={cn(
        "flex max-h-80 min-w-0 flex-[1_1_18rem] flex-col gap-1.5 rounded-control border border-border bg-background/40 p-2.5",
        className
      )}
    >
      <span className="text-meta font-medium text-muted-foreground">
        {choice.name}
      </span>
      <Words
        part="preview"
        owner={choice}
        className="min-h-0 flex-1 overflow-y-auto [&_img]:max-h-52"
      >
        {choice.preview ?? ""}
      </Words>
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
