/**
 * A setup as one sheet (ADR 0140, decisions 7 and 8): its steps in a
 * list, each with its mark, and one button that runs what is left. The
 * engine runs it; closed, it goes on, and its row says where it is. What
 * its programs print, or what a step that stopped leaves the Person to
 * do, stays under Details, closed until the Person opens them. A step
 * that did not finish is drawn as one that waits, never as broken, and
 * only a step that waits for the Person calls them: they have lost
 * nothing (#3378). It knows no Harness and no App: who draws it gives its
 * head, its words, its mark and its calls.
 */
import { type ReactNode, useState } from "react"
import { CircleAlertIcon, CircleCheckIcon, CircleIcon } from "lucide-react"
import {
  type SetupOf,
  type StepOf,
  stepsLeft,
  stepWord,
  stoppedAt,
} from "../lib/setup"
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
  const [details, setDetails] = useState(false)
  // Stopped by the Person, its steps wait as before they ran: the sheet
  // says so, as nothing else does (#3378).
  const [stopped, setStopped] = useState(false)
  // A run started anew, from here or elsewhere, is not the one stopped.
  const [running, setRunning] = useState(setup.running)
  if (setup.running !== running) {
    setRunning(setup.running)
    if (setup.running) setStopped(false)
  }
  const said =
    stopped && !setup.running && !setup.ready && !stoppedAt(setup, alone)
      ? {
          title: stepsLeft(setup, alone),
          says: "You stopped it. Nothing is lost.",
        }
      : head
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
            <DialogTitle>{said.title}</DialogTitle>
            <DialogDescription>{said.says}</DialogDescription>
          </div>
        </DialogHeader>
        <ol className="flex flex-col divide-y">
          {setup.steps.map((step) => (
            // Its head says why it stopped already, where it does.
            <Step
              key={step.id}
              step={step}
              note={step.note !== said.says}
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
          <Collapsible open={details} onOpenChange={setDetails}>
            <CollapsibleTrigger className="rounded-control text-meta text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
              {details ? "Hide details" : "Show details"}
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
              onClick={() =>
                void act(onStop).then((done) => done && setStopped(true))
              }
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
  /** Whether the rest goes on without it: failed, it is off for now
   * (#3359). */
  holdsNothing: boolean
  /** Runs it alone, where it can be. */
  again?: () => void
  busy: boolean
}) {
  // Not finished, it waits as it did before it ran (#3378).
  const looks = step.state === "failed" ? "waiting" : step.state
  const word =
    looks !== step.state && holdsNothing ? "Off for now" : stepWord(step)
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
                looks === "asks" && "text-attention"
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
          <span className="mt-1.5 text-meta text-muted-foreground">
            {step.note}
          </span>
        )}
        {again && (
          <Button
            size="xs"
            variant="link"
            className="mt-1 h-auto self-start px-0 text-foreground"
            disabled={busy}
            onClick={again}
          >
            Turn on
          </Button>
        )}
      </div>
    </li>
  )
}
