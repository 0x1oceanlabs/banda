/**
 * Reply with a quote in an Arc's chat (#2742, row 68): the line over the
 * composer that says which message the next one answers, with × to drop
 * it, and the quote a reply's bubble carries over its words. The engine
 * keeps which (`replies`), and its Harness reads that message's first line
 * before the reply.
 */
import { useState } from "react"
import type { Image, Item, ItemId } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { ReplyIcon, XIcon } from "lucide-react"
import { Docked } from "../entries/parts/Card"

/** Whose a quoted message is and its first line: "You: …" for the
 * Person's own, another Project's Task by its title, else the Agent's by
 * `agent`, as an Arc by its name. */
function quoted(item: Item, agent: string): string {
  const body = item.body.kind === "message" ? item.body : undefined
  const who =
    item.author.kind === "person" ? "You" : (body?.from?.title ?? agent)
  const first = body?.text.split("\n").find((line) => line.trim() !== "")
  return `${who}: ${first?.trim() ?? "(images)"}`
}

/** The line over the composer while the next message answers `item`. */
export function ReplyLine({
  item,
  agent,
  onDrop,
}: {
  item: Item
  /** Whom the Person writes to, as the quote names the Agent's message. */
  agent: string
  onDrop: () => void
}) {
  return (
    <Docked
      label="Reply"
      className="flex items-center gap-2 py-1 pr-1.5 pl-4 text-muted-foreground"
    >
      <ReplyIcon className="size-3.5 shrink-0" />
      <span className="min-w-0 flex-1 truncate">
        Reply to {quoted(item, agent)}
      </span>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label="Don't reply"
        title="Don't reply"
        onClick={onDrop}
      >
        <XIcon />
      </Button>
    </Docked>
  )
}

/** The quote a reply's bubble carries over its words: whose and the first
 * line of what it answers, or that it is gone. */
export function ReplyQuote({
  item,
  agent,
}: {
  item: Item | "gone"
  agent: string
}) {
  return (
    <span className="mb-1 block truncate border-l-2 border-border pl-2 text-meta text-muted-foreground">
      {item === "gone" ? "A message removed" : quoted(item, agent)}
    </span>
  )
}

/** Sends a message, answering the one `replies` names, if one; why one
 * did not go it says to `told` alone, if given (#4422). */
type Send = (
  text: string,
  images: Image[],
  steer: boolean,
  replies?: string,
  told?: (why: string) => void,
  went?: () => void
) => Promise<boolean>

/** The message the next one answers in an Arc's chat; none where the
 * Thread is no Arc's: kept with its Thread so another's composer does
 * not take it, and dropped once the Thread has it no more, as one taken
 * back. Its act, `reply`, which puts the `composer` in focus; the line
 * over the composer; and `send`, which sends with it and then drops it,
 * but one picked meanwhile. */
export function useReplying(
  thread: string | null,
  state: { items: Item[]; kind?: string; title: string } | undefined,
  send: Send,
  composer: { current: { focus: () => void } | null }
) {
  const [replying, setReplying] = useState<{ thread: string; item: ItemId }>()
  const arc = state?.kind === "arc" ? state.title : undefined
  const items = state?.items
  const to =
    arc !== undefined && replying?.thread === thread
      ? items?.find((one) => one.id === replying.item)
      : undefined
  return {
    reply:
      arc !== undefined && thread !== null
        ? (item: Item) => {
            setReplying({ thread, item: item.id })
            composer.current?.focus()
          }
        : undefined,
    line: to && arc !== undefined && (
      <ReplyLine item={to} agent={arc} onDrop={() => setReplying(undefined)} />
    ),
    send: (
      text: string,
      images: Image[],
      steer: boolean,
      told?: (why: string) => void,
      went?: () => void
    ) =>
      send(text, images, steer, to?.id, told, went).then((sent) => {
        if (sent) setReplying((now) => (now?.item === to?.id ? undefined : now))
        return sent
      }),
  }
}
