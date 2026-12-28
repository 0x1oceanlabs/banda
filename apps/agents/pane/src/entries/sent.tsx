/**
 * What this Thread's Agent asked or told another Task (ADR 0166,
 * decision 11): where it sent it, to whom and what, and how it
 * stands, which Banda moves on as it goes. Its own call's
 * line leaves the work, as this says it (`timeline.ts`). A Task of this
 * Project opens beside, in the new window as a tab of the card, as it is
 * of this Task's work (#4264); one of another Project there, and one of
 * another machine nowhere, as a message's writer does.
 */
import {
  ArrowRightIcon,
  CheckIcon,
  CircleXIcon,
  CornerDownRightIcon,
  HourglassIcon,
  ShieldIcon,
} from "lucide-react"
import type { FromTask, SentBody, SentState } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { cn } from "@banda/ui/lib/utils"
import { useOpens } from "../lines/opens"
import { Quiet, TONES } from "../lines/quiet"
import { useThreadAround } from "../thread/context"
import { Time } from "./notice"
import { TaskMessage, THREAD_ZOOM, useOpenFrom } from "./parts/Messages"
import { FADES } from "./parts/RowTrigger"
import type { EntryProps } from "./types"

export function SentEntry({ item, goesTo, found }: EntryProps<"sent">) {
  const { acts, arc } = useThreadAround()
  const { to, text, tells = false, state } = item.body
  const listed = goesTo && goesTo !== "gone" ? goesTo : undefined
  const name = to.title || listed?.title || "a Task"
  const where = [
    to.project_name && `in ${to.project_name}`,
    to.machine && `on ${to.machine}`,
  ].filter(Boolean)
  // Of another Project, it opens there once that Project named it.
  const elsewhere: FromTask | undefined =
    to.project && to.title
      ? {
          project: to.project,
          thread: to.thread,
          project_name: to.project_name ?? "",
          title: to.title,
          machine: to.machine,
        }
      : undefined
  const there = useOpenFrom(elsewhere)
  const opens = to.project ? there : listed && (() => acts.openAsked(listed))
  const verb = tells ? "Told" : "Asked"
  const title = `${verb} ${name}`
  const look = STANDS[state](item.body)
  const letter = (
    <div
      className={cn(
        "text-prose wrap-anywhere whitespace-pre-wrap",
        THREAD_ZOOM
      )}
    >
      {text}
    </div>
  )
  if (arc)
    return (
      <ArcSent
        title={[title, ...where].join(" ")}
        at={item.at}
        look={look}
        found={found}
      >
        {letter}
        {opens && (
          <Button
            variant="ghost"
            size="xs"
            className="-ml-2 text-muted-foreground"
            onClick={opens}
          >
            Open {name}
          </Button>
        )}
      </ArcSent>
    )
  return (
    <div
      role="group"
      aria-label={title}
      className="w-fit max-w-[86%] min-w-0 @max-lg/thread:max-w-full"
    >
      <div
        className={cn(
          "flex items-center gap-x-3 gap-y-1 text-meta text-muted-foreground",
          // A short status shares the header with a fading Task name.
          // A reason or a machine name needs room of its own.
          state !== "answered" &&
            (state !== "delivered" || tells) &&
            "flex-wrap"
        )}
      >
        <div className="flex min-w-0 items-center gap-1.5">
          <ArrowRightIcon className="size-3.5 shrink-0" />
          {verb}
          {opens ? (
            <Button
              variant="ghost"
              size="xs"
              className="-mx-2 min-w-0 shrink text-foreground"
              aria-label={`Open ${name}`}
              title={name}
              onClick={opens}
            >
              <span className={FADES}>{name}</span>
            </Button>
          ) : (
            <span className="font-medium wrap-anywhere text-foreground">
              {name}
            </span>
          )}
        </div>
        <Stands look={look} />
      </div>
      {where.length > 0 && (
        <div className="text-meta wrap-anywhere text-muted-foreground">
          {where.join(" ")}
        </div>
      )}
      <TaskMessage text={text} found={found}>
        {letter}
      </TaskMessage>
    </div>
  )
}

/** An Arc's: the grey line, "Asked Compare providers · 10:14 ·
 * delivered", which opens to the letter and to its Task (#5698). */
function ArcSent({
  title,
  at,
  look,
  found = false,
  children,
}: {
  title: string
  at: number
  look: Look
  found?: boolean
  children: React.ReactNode
}) {
  const [row, shows] = useOpens(found, true)
  const stands = look.quiet ?? look.compact ?? look.words
  return (
    <div role="group" aria-label={title}>
      <Quiet
        ref={row}
        parts={[
          title,
          <Time at={at} />,
          stands[0]!.toLowerCase() + stands.slice(1),
        ]}
        tone={look.tone}
        {...shows}
      >
        {children}
      </Quiet>
    </div>
  )
}

/** How a message stands: in colour only where its
 * Person is asked, or it came to nothing. */
function Stands({
  look: { icon: Icon, words, compact, tone },
}: {
  look: Look
}) {
  return (
    <div
      data-slot="sent-stands"
      className={cn(
        "flex items-center gap-1.5 text-meta text-muted-foreground [&_svg]:size-3.5 [&_svg]:shrink-0",
        "ml-auto max-w-full shrink-0 wrap-anywhere",
        tone && TONES[tone]
      )}
    >
      <Icon />
      <span className="min-w-0">{compact ?? words}</span>
    </div>
  )
}

type Look = {
  icon: typeof CheckIcon
  words: string
  compact?: string
  /** What an Arc's grey line says of it, after whom and when. */
  quiet?: string
  tone?: keyof typeof TONES
}

/** Each state's look; `why` is Banda's word of why it came to nothing. */
const STANDS: Record<SentState, (sent: SentBody) => Look> = {
  waits: ({ to }) => ({
    icon: HourglassIcon,
    words: `Waits for ${to.machine ?? "its machine"}`,
  }),
  held: () => ({
    icon: ShieldIcon,
    words: "Held: that Task's Person lets it in or not",
    tone: "attention",
  }),
  delivered: ({ tells }) => ({
    icon: CheckIcon,
    words: tells ? "Delivered · no reply asked" : "Delivered",
    quiet: "delivered",
  }),
  answered: () => ({
    icon: CornerDownRightIcon,
    words: "Answered · see below",
    compact: "Answered",
  }),
  refused: ({ why }) => ({
    icon: CircleXIcon,
    words: why ? `Refused: ${why}` : "Refused",
    tone: "destructive",
  }),
  undelivered: ({ why }) => ({
    icon: CircleXIcon,
    words: why ? `Not delivered: ${why}` : "Not delivered",
    tone: "destructive",
  }),
}
