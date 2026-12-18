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
  ExternalLinkIcon,
  HourglassIcon,
  ShieldIcon,
} from "lucide-react"
import type { FromTask, SentBody, SentState } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { cn } from "@banda/ui/lib/utils"
import { useThreadAround } from "../thread/context"
import { Card, CardBody } from "./parts/Card"
import { MESSAGE, useClamp } from "./parts/clamp"
import { TaskMessage, THREAD_ZOOM, openElsewhere } from "./parts/Messages"
import { FADES } from "./parts/RowTrigger"
import type { EntryProps } from "./types"

export function SentEntry({ item, goesTo, found }: EntryProps<"sent">) {
  const { acts, card } = useThreadAround()
  const { to, text, tells = false, state } = item.body
  const clamp = useClamp(MESSAGE)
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
  const opens = to.project
    ? openElsewhere(acts.openFrom, elsewhere)
    : listed && (() => acts.openAsked(listed))
  const verb = tells ? "Told" : "Asked"
  const title = `${verb} ${name}`
  const look = STANDS[state](item.body)
  if (card) {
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
          <Stands look={look} inline />
        </div>
        {where.length > 0 && (
          <div className="text-meta wrap-anywhere text-muted-foreground">
            {where.join(" ")}
          </div>
        )}
        <TaskMessage text={text} found={found}>
          <div
            className={cn(
              "text-prose wrap-anywhere whitespace-pre-wrap",
              THREAD_ZOOM
            )}
          >
            {text}
          </div>
        </TaskMessage>
      </div>
    )
  }
  return (
    <Card
      icon={<ArrowRightIcon />}
      title={title}
      detail={
        where.length > 0 && (
          <span className="min-w-0 truncate text-muted-foreground">
            {where.join(" ")}
          </span>
        )
      }
      action={
        opens && (
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={`Open ${name}`}
            title={`Open ${name}`}
            onClick={opens}
          >
            <ExternalLinkIcon />
          </Button>
        )
      }
    >
      <CardBody className="gap-1" {...clamp.scope}>
        <div {...clamp.box(cn("text-prose whitespace-pre-wrap", THREAD_ZOOM))}>
          {text}
        </div>
        {clamp.toggle}
      </CardBody>
      <Stands look={look} />
    </Card>
  )
}

/** How a message stands: in colour only where its
 * Person is asked, or it came to nothing. */
function Stands({
  look: { icon: Icon, words, compact, tone },
  inline,
}: {
  look: Look
  inline?: boolean
}) {
  return (
    <div
      data-slot="sent-stands"
      className={cn(
        "flex items-center gap-1.5 text-meta text-muted-foreground [&_svg]:size-3.5 [&_svg]:shrink-0",
        inline
          ? "ml-auto max-w-full shrink-0 wrap-anywhere"
          : "border-t px-3 py-2",
        tone
      )}
    >
      <Icon />
      <span className="min-w-0">{inline ? (compact ?? words) : words}</span>
    </div>
  )
}

type Look = {
  icon: typeof CheckIcon
  words: string
  compact?: string
  tone?: string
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
    tone: "text-attention",
  }),
  delivered: ({ tells }) => ({
    icon: CheckIcon,
    words: tells ? "Delivered · no reply asked" : "Delivered",
  }),
  answered: () => ({
    icon: CornerDownRightIcon,
    words: "Answered · see below",
    compact: "Answered",
  }),
  refused: ({ why }) => ({
    icon: CircleXIcon,
    words: why ? `Refused: ${why}` : "Refused",
    tone: "text-destructive",
  }),
  undelivered: ({ why }) => ({
    icon: CircleXIcon,
    words: why ? `Not delivered: ${why}` : "Not delivered",
    tone: "text-destructive",
  }),
}
