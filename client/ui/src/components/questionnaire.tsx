/**
 * shadcn's Questionnaire (2026-08) in the Banda look: one question at a
 * time, its choices as plates with their keys, the Person's own words as the
 * last row of the same list (docs/design/README.md, #1513). The headless
 * part, `@shadcn/react/questionnaire`, keeps the keys: 1–9 pick, ↑↓ move
 * between answers, Enter goes on. Who shows it says what Next, Skip and
 * Submit do, so its buttons are the caller's.
 */
import * as React from "react"
import { Questionnaire as QuestionnairePrimitive } from "@shadcn/react/questionnaire"
import { CheckIcon, PencilIcon } from "lucide-react"

import { Kbd } from "@banda/ui/components/kbd"
import { cn } from "@banda/ui/lib/utils"

function Questionnaire({
  className,
  ...props
}: React.ComponentProps<typeof QuestionnairePrimitive.Root>) {
  return (
    <QuestionnairePrimitive.Root
      data-slot="questionnaire"
      className={cn("flex w-full min-w-0 flex-col gap-3", className)}
      {...props}
    />
  )
}

function QuestionnaireItem({
  className,
  ...props
}: React.ComponentProps<typeof QuestionnairePrimitive.Item>) {
  return (
    <QuestionnairePrimitive.Item
      data-slot="questionnaire-item"
      className={cn(
        "flex min-w-0 flex-col gap-2 border-0 p-0 outline-none",
        className
      )}
      {...props}
    />
  )
}

function QuestionnaireTitle({
  className,
  ...props
}: React.ComponentProps<typeof QuestionnairePrimitive.Title>) {
  return (
    <QuestionnairePrimitive.Title
      data-slot="questionnaire-title"
      className={cn(
        "p-0 text-ui font-medium text-pretty wrap-break-word",
        className
      )}
      {...props}
    />
  )
}

function QuestionnaireDescription({
  className,
  ...props
}: React.ComponentProps<typeof QuestionnairePrimitive.Description>) {
  return (
    <QuestionnairePrimitive.Description
      data-slot="questionnaire-description"
      className={cn(
        "-mt-1 text-meta text-pretty text-muted-foreground",
        className
      )}
      {...props}
    />
  )
}

function QuestionnaireChoices({
  className,
  ...props
}: React.ComponentProps<typeof QuestionnairePrimitive.Choices>) {
  return (
    <QuestionnairePrimitive.Choices
      data-slot="questionnaire-choices"
      className={cn(
        "group/questionnaire-choices grid min-w-0 grid-cols-1 gap-2",
        className
      )}
      {...props}
    />
  )
}

/** What every plate has, the one words are written in too. */
const EDGE =
  "w-full rounded-control border border-foreground/12 text-ui transition-colors outline-none hover:bg-foreground/5"
/** A plate's key. */
const CAP =
  "border-foreground/12 bg-transparent font-normal pointer-coarse:hidden"
/** A plate, what is pressed to answer (Roma, 2026-12-29): an edge, 36 px
 * with one line, 5% under the hand, and the one picked 8% and a stronger
 * edge, with no colour. */
export const PLATE = `${EDGE} flex min-h-9 cursor-pointer gap-3 px-2.75 py-1.75 text-start select-none data-checked:border-foreground/40 data-checked:bg-foreground/8`

/** A choice: a plate with its mark, its name and its key. */
function QuestionnaireChoice({
  children,
  className,
  ...props
}: React.ComponentProps<typeof QuestionnairePrimitive.Choice>) {
  return (
    <QuestionnairePrimitive.Choice
      data-slot="questionnaire-choice"
      className={cn(
        PLATE,
        "group/questionnaire-choice relative items-start",
        "has-[>input:focus-visible]:ring-2 has-[>input:focus-visible]:ring-ring/50 data-invalid:border-destructive",
        "data-disabled:pointer-events-none data-disabled:cursor-not-allowed data-disabled:opacity-50",
        className
      )}
      {...props}
    >
      <QuestionnairePrimitive.ChoiceInput
        data-slot="questionnaire-choice-input"
        className="absolute inset-0 z-raised size-full cursor-pointer opacity-0"
      />
      <span
        aria-hidden="true"
        data-slot="questionnaire-choice-indicator"
        className="pointer-events-none relative flex size-4 shrink-0 translate-y-0.5 items-center justify-center rounded-mark border border-foreground/30 group-data-[type=radio]/questionnaire-choice:rounded-full group-data-checked/questionnaire-choice:border-primary group-data-checked/questionnaire-choice:bg-primary group-data-checked/questionnaire-choice:text-primary-foreground"
      >
        <span
          data-slot="questionnaire-choice-indicator-dot"
          className="hidden size-1.5 rounded-full bg-primary-foreground group-data-[type=checkbox]/questionnaire-choice:hidden group-data-checked/questionnaire-choice:block"
        />
        <CheckIcon
          data-slot="questionnaire-choice-indicator-check"
          className="hidden size-3 group-data-[type=radio]/questionnaire-choice:hidden group-data-checked/questionnaire-choice:block"
        />
      </span>
      <QuestionnairePrimitive.ChoiceLabel
        data-slot="questionnaire-choice-label"
        className="flex min-w-0 flex-1 flex-col wrap-anywhere"
      >
        {children}
      </QuestionnairePrimitive.ChoiceLabel>
      <QuestionnairePrimitive.ChoiceShortcut
        data-slot="questionnaire-choice-shortcut"
        render={
          <Kbd
            className={cn(
              CAP,
              "ms-auto hidden group-data-[shortcut]/questionnaire-choice:inline-flex"
            )}
          />
        }
      />
    </QuestionnairePrimitive.Choice>
  )
}

function QuestionnaireChoiceDescription({
  className,
  ...props
}: React.ComponentProps<"span">) {
  return (
    <span
      data-slot="questionnaire-choice-description"
      // What it holds to click stands over the choice's field, which
      // covers its row.
      className={cn(
        "text-meta text-muted-foreground [&_a]:relative [&_a]:z-float [&_button]:relative [&_button]:z-float",
        className
      )}
      {...props}
    />
  )
}

/** The Person's own words, as the last plate of the choices, a pencil in
 * the place of their marks: its key shows until it holds the focus. */
function QuestionnaireInput({
  className,
  shortcut,
  ...props
}: React.ComponentProps<typeof QuestionnairePrimitive.Input> & {
  shortcut?: string
}) {
  return (
    <div
      data-slot="questionnaire-input-wrapper"
      className="group/questionnaire-input relative w-full min-w-0"
    >
      <PencilIcon
        aria-hidden="true"
        className="pointer-events-none absolute top-2.5 left-3 size-4 text-muted-foreground"
      />
      <QuestionnairePrimitive.Input
        data-slot="questionnaire-input"
        className={cn(
          // Its words start under the choices' names.
          EDGE,
          "block h-9 min-w-0 bg-transparent pr-3 pl-9.75 placeholder:text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-50 aria-invalid:border-destructive data-filled:border-foreground/40 data-filled:bg-foreground/8",
          shortcut && "pr-10 pointer-coarse:pr-3",
          className
        )}
        {...props}
      />
      {shortcut && (
        <Kbd
          aria-hidden="true"
          className={cn(
            CAP,
            "absolute top-2 right-3 group-focus-within/questionnaire-input:hidden"
          )}
        >
          {shortcut}
        </Kbd>
      )}
    </div>
  )
}

function QuestionnaireError({
  className,
  ...props
}: React.ComponentProps<typeof QuestionnairePrimitive.Error>) {
  return (
    <QuestionnairePrimitive.Error
      data-slot="questionnaire-error"
      className={cn("text-meta text-destructive", className)}
      {...props}
    />
  )
}

export {
  Questionnaire,
  QuestionnaireChoice,
  QuestionnaireChoiceDescription,
  QuestionnaireChoices,
  QuestionnaireDescription,
  QuestionnaireError,
  QuestionnaireInput,
  QuestionnaireItem,
  QuestionnaireTitle,
}
