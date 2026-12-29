/**
 * What this Thread's Agent asked or told another Task (ADR 0166,
 * decision 11): where it sent it, to whom and what, and how it
 * stands, which Banda moves on as it goes. Its own call's
 * line leaves the work, as this says it (`timeline.ts`). A Task of this
 * Project opens beside, in the new window as a tab of the card, as it is
 * of this Task's work (#4264); one of another Project there, and one of
 * another machine nowhere, as a message's writer does.
 */
import type { FromTask, SentBody, SentState } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { useOpens } from "../lines/opens"
import { Quiet, type TONES } from "../lines/quiet"
import { useThreadAround } from "../thread/context"
import { Time } from "./notice"
import { THREAD_ZOOM, useOpenFrom } from "./parts/Messages"
import type { EntryProps } from "./types"

export function SentEntry({ item, goesTo, found }: EntryProps<"sent">) {
  const { acts } = useThreadAround()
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
      className={`text-prose wrap-anywhere whitespace-pre-wrap ${THREAD_ZOOM}`}
    >
      {text}
    </div>
  )
  const [row, shows] = useOpens(found ?? false, true)
  const stands = look.quiet ?? look.compact ?? look.words
  // The grey line, "Asked Compare providers · 10:14 · delivered", which
  // opens to the letter and to its Task (#5698).
  return (
    <div role="group" aria-label={title}>
      <Quiet
        ref={row}
        parts={[
          [title, ...where].join(" "),
          <Time at={item.at} />,
          stands[0]!.toLowerCase() + stands.slice(1),
        ]}
        tone={look.tone}
        {...shows}
      >
        {letter}
        {opens && (
          <Button
            variant="ghost"
            size="xs"
            // A long title is cut at the column's edge.
            className="-ml-2 max-w-full min-w-0 text-muted-foreground"
            onClick={opens}
          >
            <span className="truncate">Open {name}</span>
          </Button>
        )}
      </Quiet>
    </div>
  )
}

type Look = {
  words: string
  compact?: string
  /** What its line says of it, after whom and when, if other words. */
  quiet?: string
  tone?: keyof typeof TONES
}

/** Each state's look; `why` is Banda's word of why it came to nothing. */
const STANDS: Record<SentState, (sent: SentBody) => Look> = {
  waits: ({ to }) => ({
    words: `Waits for ${to.machine ?? "its machine"}`,
  }),
  held: () => ({
    words: "Held: that Task's Person lets it in or not",
    tone: "attention",
  }),
  delivered: ({ tells }) => ({
    words: tells ? "Delivered · no reply asked" : "Delivered",
    quiet: "delivered",
  }),
  answered: () => ({
    words: "Answered · see below",
    compact: "Answered",
  }),
  refused: ({ why }) => ({
    words: why ? `Refused: ${why}` : "Refused",
    tone: "destructive",
  }),
  undelivered: ({ why }) => ({
    words: why ? `Not delivered: ${why}` : "Not delivered",
    tone: "destructive",
  }),
}
