/**
 * New, a Task or an Arc not yet started (ADR 0231): one page, whose
 * message box stands in the middle and says itself where it starts and
 * who works. Over the box the switch between the two, and a line where
 * something needs saying ({@link Over}); under it, quiet, what connects an
 * Agent while none is ready, or on a first run what each of the two is and
 * what one may ask, and what else the tab may be ({@link Under}). Neither
 * moves the box.
 */
import type { Engine } from "@banda/contract"
import { ArcOrb } from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import { Segment, Segments } from "@banda/ui/components/segments"
import { useNothingDone } from "@banda/ui/hooks/use-item"
import { useNoProjects } from "@banda/ui/hooks/use-projects"
import { useSlot } from "@banda/ui/slots"
import { CircleAlertIcon, MessageSquareIcon } from "lucide-react"
import { cn } from "@banda/ui/lib/utils"
import { DOCK_LINE, Docked } from "../entries/parts/Card"
import { CHAT } from "./chat-layout"
import type { ThreadArgs } from "./session"

/** What an Arc and a Task are, and what a Person may ask of their first
 * ones (#5597, #5896). */
const ARC = {
  is: "Tell it what you work on. It starts Tasks, leads them, and tells you here.",
  tries: [
    "Lead the launch of my site",
    "Tell me every morning what waits for me",
    "Watch my pull requests and tell me what matters",
  ],
}
const TASK = {
  is: "One piece of work. It is done when you say so.",
  tries: [
    "Explain how this project works",
    "Find a bug and fix it",
    "Make a small page about my shop",
  ],
}

export function Over({
  engine,
  arc,
  disabled,
  row,
  onArc,
  children,
}: {
  engine: Engine
  arc: boolean
  disabled: boolean
  /** What its box's row says, where a place writes, as the phone, and no
   * box is drawn. */
  row?: React.ReactNode
  /** Sets it to an Arc, or back; `pointed`, by a click, after which the
   * keys are the message box's; `none`, no Project is anywhere. */
  onArc: (arc: boolean, pointed: boolean, none: boolean) => void
  /** The lines over the box: they lift the switch alone. */
  children?: React.ReactNode
}) {
  const none = useNoProjects(engine)
  const kind = (is: boolean, name: string, icon: React.ReactNode) => (
    <Segment
      checked={arc === is}
      disabled={disabled}
      // The caret stays where it is in the words.
      onMouseDown={(event) => event.preventDefault()}
      onClick={(event) => onArc(is, event.detail > 0, none)}
    >
      {icon}
      {name}
    </Segment>
  )
  return (
    <div
      data-dock="tile"
      className={`${CHAT.start} flex flex-col gap-2 pt-3 pb-3`}
    >
      <Segments aria-label="Start" className="self-center">
        {kind(false, "Task", <MessageSquareIcon />)}
        {kind(true, "Arc", <ArcOrb />)}
      </Segments>
      {row && <div className="@container/box flex justify-center">{row}</div>}
      {children}
    </div>
  )
}

/** Why it starts on another account than one chose: the one chosen is not
 * on the machine it moved to, or what the choice itself says. */
export function Lacks({
  account,
  on,
  starts,
  why,
}: {
  /** The account chosen that machine `on` has not. */
  account?: string
  on: string
  starts?: string
  why?: React.ReactNode
}) {
  if (!account) return why ? <Said>{why}</Said> : null
  return (
    <Said>
      {account} is not on {on}.{starts && ` It starts on ${starts}.`}
    </Said>
  )
}

/** A line over the box. */
function Said({ children }: { children: React.ReactNode }) {
  return (
    <Docked
      label="Before it starts"
      role="status"
      className={cn(DOCK_LINE, "text-meta text-muted-foreground")}
    >
      <CircleAlertIcon />
      <span className="min-w-0 flex-1">{children}</span>
    </Docked>
  )
}

export function Under({
  engine,
  account,
  args,
  disabled,
  onAccount,
  onTry,
  instead,
}: {
  engine: Engine
  /** The account it starts on. */
  account: string | undefined
  /** Its Pane's: whether it is an Arc, and its Person's first. */
  args: Pick<ThreadArgs, "arc" | "first">
  disabled: boolean
  onAccount: (account: string) => void
  /** Puts an example's words in the message box, for the Person to send. */
  onTry: (words: string) => void
  /** What the Window offers in its place, as a new tile's first screen
   * (`PaneProps.instead`). */
  instead?: React.ReactNode
}) {
  // While no Agent is ready, what sets one up stands in place of the
  // examples.
  const [connect] = useSlot("task.connect")
  // Until the Person has one finished piece of work, it says what it is.
  const learns = useNothingDone(useNoProjects(engine))
  const kind = args.arc ? ARC : TASK
  const tries = args.arc ? args.first : learns
  const first = (learns || tries) && (
    <div className="flex flex-col items-center gap-2">
      {learns && (
        <p className="text-center text-meta text-muted-foreground">{kind.is}</p>
      )}
      {tries && (
        <div className="flex flex-col items-center gap-px">
          {kind.tries.map((words) => (
            <Button
              key={words}
              variant="ghost"
              className="font-normal text-muted-foreground"
              disabled={disabled}
              onClick={() => onTry(words)}
            >
              {words}
            </Button>
          ))}
        </div>
      )}
    </div>
  )
  return (
    <div
      className={`${CHAT.start} flex min-h-0 flex-[1_1_0] flex-col items-center gap-6 overflow-y-auto pb-6`}
    >
      {connect ? (
        <connect.Fill
          engine={engine}
          startsOn={account}
          // The Thread starts on the one the Person made ready.
          onReady={(ready) => ready !== account && onAccount(ready)}
          otherwise={first}
        />
      ) : (
        first
      )}
      {instead}
    </div>
  )
}
