/**
 * A Task's Plan (ADR 0163): the steps of its work across its turns, as
 * its Agent keeps them with `plan`, in the details card's first section.
 * A step done and one to do are quiet; the one done now turns only while
 * the Task works; colour is only on a step that waits for the Person,
 * which says what they are to do. The Person changes none of it here:
 * a step that has a place in the Task's messages is a button that goes
 * there. In the new window its count is its section's sum (#3822).
 *
 * An Arc's is `brief` (#5769): folded, it still shows the step done now,
 * or the one that waits, which is plain there, as "For you" over it has
 * said it.
 */
import { useContext } from "react"
import type { TaskStep } from "@banda/contract/agents"
import {
  DetailsSection,
  ROW_HOVER,
  SectionFold,
} from "@banda/ui/components/thread-details"
import { cn } from "@banda/ui/lib/utils"
import { StepMark } from "../entries/parts/Plan"
import { around, progress } from "./plan"

export function TaskPlan({
  steps,
  working,
  onGo,
  brief = false,
  most,
}: {
  /** An Arc's (above). */
  brief?: boolean
  steps: TaskStep[]
  /** Shows this many steps at most, about the one done now, and says how
   * many more there are. */
  most?: number
  /** The Task works: the step done now turns. */
  working: boolean
  /** Goes to the item a step last changed at; with none, they are read. */
  onGo?: (at: string) => void
}) {
  const bare = useContext(SectionFold) === null
  const far = progress(steps)
  if (!far) return null
  const count = (
    <span
      className={cn(
        "font-normal tabular-nums",
        far.waits && !brief && "font-medium text-attention"
      )}
    >
      {far.done} of {far.of}
    </span>
  )
  const row = ({ text, state, needs, at }: TaskStep, index: number) => {
    const look =
      "flex w-full items-start gap-2 rounded-control px-2 py-1.5 text-left"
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
        data-now={state === "in_progress" || state === "waits" ? "" : undefined}
        className="text-ui text-muted-foreground data-now:text-foreground"
      >
        {at && onGo ? (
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
  }
  const now = steps.find(
    ({ state }) => state === "in_progress" || state === "waits"
  )
  const shown = around(steps, most)
  return (
    <DetailsSection
      name="Plan"
      sum={count}
      still={brief && now && <ol className={STEPS}>{row(now, 0)}</ol>}
    >
      {bare && (
        <div className="flex h-7 items-center px-2 text-meta font-medium text-muted-foreground">
          <span className="flex-1">Plan</span>
          {count}
        </div>
      )}
      {shown.before > 0 && (
        <p className={MORE}>
          {shown.before} {shown.done ? "done before" : "before"}
        </p>
      )}
      <ol className={STEPS}>{shown.steps.map(row)}</ol>
      {shown.after > 0 && <p className={MORE}>{shown.after} more</p>}
    </DetailsSection>
  )
}

const STEPS = "flex flex-col gap-px"
const MORE = "-mt-0.5 px-2 text-meta text-muted-foreground"

function Mark({
  state,
  working,
  plain,
}: Pick<TaskStep, "state"> & { working: boolean; plain: boolean }) {
  if (state === "waits" && !plain)
    return <Dot className="border-attention text-attention" />
  // At rest nothing turns: the step it left off at is a dot.
  if (state === "waits" || (state === "in_progress" && !working))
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
