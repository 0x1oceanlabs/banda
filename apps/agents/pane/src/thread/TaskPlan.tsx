/**
 * A Task's Plan (ADR 0163): the steps of its work across its turns, as
 * its Agent keeps them with `plan`, in the details card's first section.
 * A step done and one to do are quiet; the one done now turns only while
 * the Task works; colour is only on a step that waits for the Person,
 * which says what they are to do. The Person changes none of it here:
 * a step that has a place in the Task's messages is a button that goes
 * there. In the new window its count is its section's sum (#3822).
 *
 * On an Arc's desk it is `brief` (#5598): a bar of its steps and one
 * line, how far it is and the step done now, which opens all the steps
 * in place and is shut at first. A step that waits is plain there, as
 * "For you" on the desk has said it.
 */
import { useContext, useState } from "react"
import type { TaskStep } from "@banda/contract/agents"
import {
  DetailsSection,
  ROW_HOVER,
  SectionFold,
} from "@banda/ui/components/thread-details"
import { cn } from "@banda/ui/lib/utils"
import { ChevronRightIcon } from "lucide-react"
import { StepMark } from "../entries/parts/Plan"
import { progress } from "./plan"

export function TaskPlan({
  steps,
  working,
  onGo,
  brief = false,
}: {
  /** An Arc's desk draws it short (above). */
  brief?: boolean
  steps: TaskStep[]
  /** The Task works: the step done now turns. */
  working: boolean
  /** Goes to the item a step last changed at. */
  onGo: (at: string) => void
}) {
  const bare = useContext(SectionFold) === null
  const [all, setAll] = useState(false)
  const far = progress(steps)
  if (!far) return null
  const count = (
    <span
      className={cn(
        "font-normal tabular-nums",
        far.waits && "font-medium text-attention"
      )}
    >
      {far.done} of {far.of}
    </span>
  )
  return (
    <DetailsSection name="Plan" sum={brief ? undefined : count}>
      {brief && (
        <button
          type="button"
          aria-expanded={all}
          title={all ? "Hide the steps" : "Show the steps"}
          className={cn(
            "flex w-full flex-col gap-1.5 rounded-control px-2 py-1 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring",
            ROW_HOVER
          )}
          onClick={() => setAll(!all)}
        >
          <span aria-hidden className="flex gap-1">
            {steps.map(({ state }, index) => (
              <span
                key={index}
                className={cn(
                  "h-0.5 flex-1 rounded-full",
                  state === "done" ? "bg-muted-foreground" : "bg-input"
                )}
              />
            ))}
          </span>
          <span className="flex min-w-0 items-center gap-1 text-meta text-muted-foreground">
            <span className="min-w-0 truncate">
              {far.done} of {far.of} done
              {far.doing && ` · ${far.doing}`}
            </span>
            <ChevronRightIcon
              aria-hidden
              className={cn(
                "size-3 shrink-0 transition-[rotate] duration-(--dur-fast) ease-(--ease) motion-reduce:transition-none",
                all && "rotate-90"
              )}
            />
          </span>
        </button>
      )}
      {bare && (
        <div className="flex h-7 items-center px-2 text-meta font-medium text-muted-foreground">
          <span className="flex-1">Plan</span>
          {count}
        </div>
      )}
      <ol className={cn("flex flex-col pb-0.5", brief && !all && "hidden")}>
        {steps.map(({ text, state, needs, at }, index) => {
          const look =
            "flex w-full items-start gap-2 rounded-control px-2 py-1 text-left"
          const inner = (
            <>
              <span
                role="img"
                aria-label={WORDS[state]}
                className="flex h-5 w-4 shrink-0 items-center justify-center"
              >
                <Mark state={state} working={working} plain={brief} />
              </span>
              <span className="min-w-0 wrap-break-word">
                {text}
                {needs && (
                  <span className="block pt-px pb-0.5 text-meta font-normal text-muted-foreground">
                    {!brief && (
                      <span className="mr-1 font-medium text-attention">
                        Waits for you
                      </span>
                    )}
                    {needs}
                  </span>
                )}
              </span>
            </>
          )
          return (
            <li
              key={index}
              data-state={state}
              // The step done now and one that waits stand out; a state's
              // underscore is a space in a class, so they share a mark.
              data-now={
                state === "in_progress" || state === "waits" ? "" : undefined
              }
              className="text-ui text-muted-foreground data-now:font-medium data-now:text-foreground"
            >
              {at ? (
                <button
                  type="button"
                  title="Show in the Task"
                  className={cn(
                    look,
                    ROW_HOVER,
                    "outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  )}
                  onClick={() => onGo(at)}
                >
                  {inner}
                </button>
              ) : (
                <div className={look}>{inner}</div>
              )}
            </li>
          )
        })}
      </ol>
    </DetailsSection>
  )
}

function Mark({
  state,
  working,
  plain,
}: Pick<TaskStep, "state"> & { working: boolean; plain: boolean }) {
  if (state === "waits")
    return (
      <Dot
        className={
          plain
            ? "border-foreground text-foreground"
            : "border-attention text-attention"
        }
      />
    )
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
