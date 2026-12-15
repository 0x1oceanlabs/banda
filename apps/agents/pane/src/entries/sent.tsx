/**
 * What this Thread's Agent asked or told another Task (ADR 0166,
 * decision 11): a card where it sent it, of whom and what, and at its
 * foot how it stands, which Banda moves on as it goes. Its own call's
 * line leaves the work, as this says it (`timeline.ts`). A Task of this
 * Project opens beside, one of another Project there, and one of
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
import { useClamp } from "./parts/clamp"
import { THREAD_ZOOM, openElsewhere } from "./parts/Messages"
import type { EntryProps } from "./types"

export function SentEntry({ item, goesTo }: EntryProps<"sent">) {
  const { acts } = useThreadAround()
  const { to, text, tells = false, state } = item.body
  const clamp = useClamp("max-h-44")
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
    : listed && (() => acts.openThread(listed))
  return (
    <Card
      icon={<ArrowRightIcon />}
      title={`${tells ? "Told" : "Asked"} ${name}`}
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
        <div
          {...clamp.box}
          className={cn(
            "text-prose whitespace-pre-wrap",
            THREAD_ZOOM,
            clamp.box.className
          )}
        >
          {text}
        </div>
        {clamp.toggle}
      </CardBody>
      <Stands look={STANDS[state](item.body)} />
    </Card>
  )
}

/** How a message stands, at its card's foot: in colour only where its
 * Person is asked, or it came to nothing. */
function Stands({ look: { icon: Icon, words, tone } }: { look: Look }) {
  return (
    <div
      data-slot="sent-stands"
      className={cn(
        "flex items-center gap-1.5 border-t px-3 py-2 text-meta text-muted-foreground [&_svg]:size-3.5 [&_svg]:shrink-0",
        tone
      )}
    >
      <Icon />
      <span className="min-w-0">{words}</span>
    </div>
  )
}

type Look = {
  icon: typeof CheckIcon
  words: string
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
