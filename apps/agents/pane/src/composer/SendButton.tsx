import type { Enter, TurnView } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { Spinner } from "@banda/ui/components/spinner"
import { useNow } from "@banda/ui/hooks/use-now"
import { isMac } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import {
  ArrowUpIcon,
  ClockIcon,
  CornerUpRightIcon,
  ListPlusIcon,
  SquareIcon,
} from "lucide-react"
import { keyFor, steers } from "./enter-key"

/** The primary button's place: in the box's one row it is a button's 32,
 * with the row's own gap before it (#5716). */
const PLACE =
  "ml-1 rounded-full in-data-[slot=composer-row]:ml-0 in-data-[slot=composer-row]:h-8 in-data-[slot=composer-row]:min-w-8"

/** Stop is also available on its own while a closed Task's side chat
 * still runs. Only the composer has the key (ADR 0071). */
export function StopButton({
  title = "Stop",
  onStop,
}: {
  title?: string
  onStop: () => void
}) {
  return (
    <Button
      size="icon-sm"
      className={PLACE}
      aria-label="Stop"
      title={title}
      onClick={onStop}
    >
      <SquareIcon className="size-2.5 fill-current" />
    </Button>
  )
}

/**
 * The composer's primary button: Stop while the Agent works and nothing is
 * written; else Send, which steers or queues while a turn runs, as Enter
 * does, and Ctrl+click the other (ADR 0010, decision 7); Send when back
 * while the message would wait for its machine (ADR 0105, Q2). It sends
 * nothing itself: it says `onSend`, with whether it goes into the turn.
 */
export function SendButton({
  name,
  enter,
  steering,
  takesOver,
  working,
  written,
  ready,
  busy,
  held,
  whenBack,
  onStop,
  stopTitle,
  plain,
  onSend,
}: {
  /** The Agent's name, for the tooltip. */
  name: string
  enter: Enter
  /** A turn runs, so a message can go into it. */
  steering: boolean
  /** The Agent works by itself, so a message is only sent: it takes over,
   * sent now or queued. */
  takesOver?: boolean
  /** The turn Stop stops. */
  working: TurnView | undefined
  written: boolean
  /** Whether a message may go now. */
  ready: boolean
  busy: boolean
  /** Why Send waits, its tooltip. */
  held?: string
  /** Send when back's tooltip at a time, while the message would wait. */
  whenBack?: (now: number) => string
  onStop: (turn: TurnView) => void
  /** Stop's tooltip, with its key. */
  stopTitle?: string
  /** In the new window, its keys: it sends by ↑ whatever it does, and
   * its tooltip says what each key does (#2742, row 60). */
  plain?: SendKeys
  /** Sends the message, into the turn if `steer`. */
  onSend: (steer: boolean) => void
}) {
  if (working && !written)
    return (
      <StopButton
        title={plain ? keyed("Stop", plain.stop) : stopTitle}
        onStop={() => onStop(working)}
      />
    )
  if (whenBack !== undefined)
    return (
      <SendWhenBack
        title={whenBack}
        disabled={!ready}
        busy={busy}
        plain={plain !== undefined}
      />
    )
  const look =
    PRIMARY[
      takesOver || !steering ? "send" : steers(enter, false) ? "steer" : "queue"
    ]
  const send = (event: React.MouseEvent<HTMLButtonElement>) => {
    if (!ready) return
    event.preventDefault()
    onSend(steers(enter, event.ctrlKey || event.metaKey))
  }
  return (
    <Button
      type="submit"
      size="icon-sm"
      // With nothing to send it is not faded but quiet (ADR 0031).
      // Held, it still takes the pointer, so its tooltip says why.
      className={cn(
        PLACE,
        "hover:bg-primary/90 disabled:bg-foreground/10 disabled:text-muted-foreground disabled:opacity-100",
        held !== undefined && "disabled:pointer-events-auto"
      )}
      aria-label={look.label}
      title={
        held ??
        (plain
          ? keysWords(look === PRIMARY.send ? undefined : enter, plain)
          : look.title?.(name, enter))
      }
      disabled={!ready}
      onClick={send}
      onContextMenu={(event) => {
        // macOS reports Control-click as a context menu instead of a click.
        if (isMac && event.ctrlKey) send(event)
      }}
    >
      {busy ? <Spinner /> : plain ? <ArrowUpIcon /> : look.icon}
    </Button>
  )
}

/** The one button's keys, as the Person has them: Esc's, while it stops
 * the turn; Enter's, and the one that sends the other way. */
export type SendKeys = { stop?: string; send?: string; other?: string }

const keyed = (what: string, key?: string) => (key ? `${what} · ${key}` : what)

/** What the keys do with a message, for the one button: "Send · Enter", or
 * while a turn runs "Steer · Enter, Queue · Ctrl+Enter", `enter`'s way
 * first. */
function keysWords(enter: Enter | undefined, keys: SendKeys): string {
  if (enter === undefined) return keyed("Send", keys.send)
  const [first, then] =
    enter === "steer" ? ["Steer", "Queue"] : ["Queue", "Steer"]
  return `${keyed(first, keys.send)}, ${keyed(then, keys.other)}`
}

/** Send while the message would wait for its machine (ADR 0105, Q2),
 * its tooltip saying until when, drawn again each second so it says the
 * time it would. Quiet with nothing to send, as Send is, it still takes
 * the pointer, so its tooltip shows. */
function SendWhenBack({
  title,
  disabled,
  busy,
  plain,
}: {
  title: (now: number) => string
  disabled: boolean
  busy: boolean
  plain: boolean
}) {
  const now = useNow(1_000)
  return (
    <Button
      type="submit"
      size={plain ? "icon-sm" : "sm"}
      className={cn(
        PLACE,
        "hover:bg-primary/90 disabled:pointer-events-auto disabled:bg-foreground/10 disabled:text-muted-foreground disabled:opacity-100",
        !plain && "gap-1.5 pr-3 pl-2.5 text-meta font-medium"
      )}
      aria-label={plain ? "Send when back" : undefined}
      title={title(now)}
      disabled={disabled}
    >
      {busy ? <Spinner /> : plain ? <ArrowUpIcon /> : <ClockIcon />}
      {!plain && "Send when back"}
    </Button>
  )
}

/** What the primary button does with a message, and says so. */
const PRIMARY: Record<
  "send" | Enter,
  {
    label: string
    icon: React.ReactNode
    title?: (name: string, enter: Enter) => string
  }
> = {
  send: { label: "Send", icon: <ArrowUpIcon /> },
  steer: {
    label: "Steer",
    icon: <CornerUpRightIcon />,
    title: (name, enter) =>
      `Steer: ${name} reads it as it works. ${keyFor(enter, "queue")} or Ctrl+click queues it.`,
  },
  queue: {
    label: "Queue",
    icon: <ListPlusIcon />,
    title: (name, enter) =>
      `Queue it: it goes once ${name} is done. ${keyFor(enter, "steer")} or Ctrl+click sends it now.`,
  },
}
