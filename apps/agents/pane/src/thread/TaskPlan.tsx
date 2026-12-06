/**
 * A Task's Plan (ADR 0163): the steps of its work across its turns, as
 * its Agent keeps them with `plan`, in the details card's first section.
 * A step done and one to do are quiet; the one done now turns only while
 * the Task works; colour is only on a step that waits for the Person,
 * which says what they are to do. The Person changes none of it here.
 */
import type { TaskStep } from "@banda/contract/agents"
import { cn } from "@banda/ui/lib/utils"
import { StepMark } from "../entries/parts/Plan"
import { progress } from "./plan"

export function TaskPlan({
  steps,
  working,
}: {
  steps: TaskStep[]
  /** The Task works: the step done now turns. */
  working: boolean
}) {
  const far = progress(steps)
  if (!far) return null
  return (
    <>
      <div className="flex h-7 items-center px-2 text-meta font-medium text-muted-foreground">
        <span className="flex-1">Plan</span>
        <span
          className={cn(
            "font-normal tabular-nums",
            far.waits && "font-medium text-attention"
          )}
        >
          {far.done} of {far.of}
        </span>
      </div>
      <ol className="flex flex-col pb-0.5">
        {steps.map(({ text, state, needs }, at) => (
          <li
            key={at}
            data-state={state}
            // The step done now and one that waits stand out; a state's
            // underscore is a space in a class, so they share a mark.
            data-now={
              state === "in_progress" || state === "waits" ? "" : undefined
            }
            className="flex items-start gap-2 px-2 py-1 text-ui text-muted-foreground data-now:font-medium data-now:text-foreground"
          >
            <span
              role="img"
              aria-label={WORDS[state]}
              className="flex h-5 w-4 shrink-0 items-center justify-center"
            >
              <Mark state={state} working={working} />
            </span>
            <span className="min-w-0 wrap-break-word">
              {text}
              {needs && (
                <span className="block pt-px pb-0.5 text-meta font-normal text-muted-foreground">
                  <span className="mr-1 font-medium text-attention">
                    Waits for you
                  </span>
                  {needs}
                </span>
              )}
            </span>
          </li>
        ))}
      </ol>
    </>
  )
}

function Mark({
  state,
  working,
}: Pick<TaskStep, "state"> & { working: boolean }) {
  if (state === "waits")
    return <Dot className="border-attention text-attention" />
  // At rest nothing turns: the step it left off at is a dot.
  if (state === "in_progress" && !working)
    return <Dot className="border-foreground text-foreground" />
  return <StepMark state={state} />
}

/** A ring with a dot in it, in its text's colour. */
function Dot({ className }: { className: string }) {
  return (
    <span
      className={cn(
        "flex size-3.5 items-center justify-center rounded-full border-[1.5px]",
        className
      )}
    >
      <span className="size-1.5 rounded-full bg-current" />
    </span>
  )
}

const WORDS: Record<TaskStep["state"], string> = {
  pending: "To do",
  in_progress: "Doing now",
  done: "Done",
  waits: "Waits for you",
}
