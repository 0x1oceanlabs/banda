/**
 * A setup as one sheet (ADR 0140, decisions 7 and 8): its steps in a
 * list, each with its mark, and one button that runs what is left. The
 * engine runs it; closed, it goes on, and its row says where it is. What
 * its programs print, or what a step that stopped leaves the Person to
 * do, stays under Details. It knows no Harness and no App: who draws it
 * gives its head, its words and its calls.
 */
import { type ReactNode, useState } from "react"
import {
  ChevronRightIcon,
  CircleAlertIcon,
  CircleCheckIcon,
  CircleIcon,
  CircleXIcon,
} from "lucide-react"
import { type SetupOf, type StepOf, stepWord, stoppedAt } from "../lib/setup"
import { cn } from "../lib/utils"
import { problem } from "../lib/words"
import { Button } from "./button"
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "./collapsible"
import { CopyButton } from "./copy-button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "./dialog"
import { Progress } from "./progress"
import { Spinner } from "./spinner"

/** Does one thing the sheet asks of the engine; refused, the sheet says
 * why. Answers whether it was done. */
export type SetupAct = (run: () => Promise<unknown>) => Promise<boolean>

export function SetupSheet({
  icon,
  head,
  setup,
  output = setup.output,
  open,
  onOpenChange,
  start,
  onStart,
  onStop,
  done = "Done",
  foot,
  alone,
  children,
}: {
  /** What stands for the thing it sets up, beside its title. */
  icon: ReactNode
  /** Its title, and a line under it. */
  head: { title: string; says: string }
  setup: SetupOf
  /** What Details shows, where that is not the setup's output as it is. */
  output?: string
  open: boolean
  onOpenChange: (open: boolean) => void
  /** What the button that runs it says. */
  start: string
  onStart: () => Promise<unknown>
  onStop: () => Promise<unknown>
  /** What the button says once it is ready. */
  done?: string
  /** A quiet line beside the button. */
  foot?: string
  /** The step that holds back nothing, by its id: once the rest is
   * ready, its own row runs it again. */
  alone?: string
  /** What a step asks of the Person in the sheet itself, under the steps. */
  children?: (act: SetupAct, busy: boolean) => ReactNode
}) {
  const [busy, setBusy] = useState(false)
  const [refused, setRefused] = useState<string>()
  const [details, setDetails] = useState<boolean>()
  const stopped = stoppedAt(setup, alone)
  const act: SetupAct = async (run) => {
    setBusy(true)
    setRefused(undefined)
    try {
      await run()
      return true
    } catch (error) {
      setRefused(problem(error))
      return false
    } finally {
      setBusy(false)
    }
  }
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="gap-3 sm:max-w-md">
        <DialogHeader className="flex-row gap-3 pr-8">
          <span className="mt-0.5 flex size-6 shrink-0 items-center justify-center">
            {icon}
          </span>
          <div className="flex min-w-0 flex-col gap-1.5">
            <DialogTitle>{head.title}</DialogTitle>
            <DialogDescription>{head.says}</DialogDescription>
          </div>
        </DialogHeader>
        <ol className="flex flex-col divide-y">
          {setup.steps.map((step) => (
            // Its head says why it stopped already, where it does.
            <Step
              key={step.id}
              step={step}
              note={step.note !== head.says}
              holdsNothing={step.id === alone}
              // Ready without it, the step that holds back nothing is run
              // alone from its own row: the sheet's button is Done then
              // (#3359).
              again={
                step.id === alone &&
                setup.ready &&
                !setup.running &&
                step.state !== "done"
                  ? () => void act(onStart)
                  : undefined
              }
              busy={busy}
            />
          ))}
        </ol>
        {children?.(act, busy)}
        {output && (
          <Collapsible
            open={details ?? stopped !== undefined}
            onOpenChange={setDetails}
          >
            <CollapsibleTrigger className="group flex items-center gap-1 rounded-control text-meta text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
              <ChevronRightIcon className="size-3.5 group-data-panel-open:rotate-90" />
              Details
            </CollapsibleTrigger>
            <CollapsibleContent>
              <div className="mt-2 flex flex-col items-end gap-1">
                <pre
                  aria-label="Details"
                  className="max-h-40 w-full overflow-auto rounded-control border p-2 text-meta [overflow-wrap:anywhere] whitespace-pre-wrap select-text"
                >
                  {output}
                </pre>
                <CopyButton text={output} label="Copy details" />
              </div>
            </CollapsibleContent>
          </Collapsible>
        )}
        {refused && (
          <p role="alert" className="text-meta text-destructive">
            {refused}
          </p>
        )}
        <div className="flex items-center justify-between gap-3">
          <p className="min-w-0 text-meta text-muted-foreground">{foot}</p>
          {setup.running ? (
            <Button
              variant="outline"
              disabled={busy}
              onClick={() => void act(onStop)}
            >
              Stop
            </Button>
          ) : setup.ready ? (
            <Button onClick={() => onOpenChange(false)}>{done}</Button>
          ) : (
            <Button disabled={busy} onClick={() => void act(onStart)}>
              {start}
            </Button>
          )}
        </div>
      </DialogContent>
    </Dialog>
  )
}

const MARK = {
  waiting: <CircleIcon className="text-muted-foreground" />,
  running: <Spinner className="text-muted-foreground" />,
  asks: <CircleAlertIcon className="text-attention" />,
  done: <CircleCheckIcon className="text-added" />,
  failed: <CircleXIcon className="text-destructive" />,
} as const

function Step({
  step,
  note,
  holdsNothing,
  again,
  busy,
}: {
  step: StepOf
  note: boolean
  /** Whether the rest goes on without it: failed, it is not kept, which
   * no one need mend now, so it calls the Person as asking does, and is
   * not drawn broken (#3359). */
  holdsNothing: boolean
  /** Runs it alone, where it can be. */
  again?: () => void
  busy: boolean
}) {
  const kept = !(holdsNothing && step.state === "failed")
  const looks = kept ? step.state : "asks"
  const word = kept ? stepWord(step) : "Not kept"
  return (
    <li className="flex gap-3 py-2.5 [&>svg]:mt-0.5 [&>svg]:size-4 [&>svg]:shrink-0">
      {MARK[looks]}
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <div className="flex items-baseline justify-between gap-3">
          <span
            className={cn(
              "text-ui font-medium",
              step.state === "waiting" && "text-muted-foreground"
            )}
          >
            {step.name}
          </span>
          {word && (
            <span
              className={cn(
                "shrink-0 text-meta text-muted-foreground",
                looks === "asks" && "text-attention",
                looks === "failed" && "text-destructive"
              )}
            >
              {word}
            </span>
          )}
        </div>
        <span className="text-meta text-muted-foreground">{step.says}</span>
        {step.state === "running" && step.share !== undefined && (
          <Progress
            aria-label={step.name}
            value={step.share}
            className="mt-1.5"
          />
        )}
        {note && step.note && (
          <span
            className={cn(
              "mt-1.5 text-meta text-muted-foreground",
              looks === "failed" && "text-destructive"
            )}
          >
            {step.note}
          </span>
        )}
        {again && (
          <Button
            size="sm"
            variant="outline"
            className="mt-2 self-start"
            disabled={busy}
            onClick={again}
          >
            {step.state === "failed" ? "Try again" : "Set up"}
          </Button>
        )}
      </div>
    </li>
  )
}
