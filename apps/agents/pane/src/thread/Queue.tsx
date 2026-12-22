import { useLayoutEffect, useRef, useState } from "react"
import { Bubble, BubbleContent } from "@banda/ui/components/bubble"
import { Button } from "@banda/ui/components/button"
import { Message, MessageContent } from "@banda/ui/components/message"
import { Textarea } from "@banda/ui/components/textarea"
import { cn } from "@banda/ui/lib/utils"
import {
  Trace,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import { PauseIcon, PlayIcon } from "lucide-react"
import { type ImageReader, MessageImages } from "../entries/parts/MessageImages"
import type { ListedThread, Now } from "@banda/contract/agents"
import {
  type QueueActions,
  type Waiting,
  waitingWord,
  whyWaits,
} from "./queued"
import { writerOf } from "./state"
import { THREAD_ZOOM, Writer, type Writers } from "../entries/parts/Messages"

/**
 * The messages that wait for their turn, after the Thread, each the
 * Person's bubble dashed, with quiet words under it (ADR 0058, decision
 * 8): one can be sent now while the Agent works, changed, or taken back.
 * A queue a stop or a restart held says so, and Continue lets it go on.
 */
export function Queue({
  waiting,
  held,
  steerable,
  now,
  name,
  busy,
  reader,
  writers,
  onOpenThread,
  ...actions
}: QueueActions &
  Writers & {
    waiting: Waiting[]
    held: boolean
    /** A turn runs that a message can go into now. */
    steerable: boolean
    /** What a message sent now does, as the engine says it. */
    now?: Now
    name: string
    busy: boolean
    reader: ImageReader
  }) {
  const why = writers.closed ? undefined : whyWaits(now, held, name)
  const sendNow =
    now === "takes_over"
      ? undefined
      : `Send it now: ${name} reads it as it works.`
  if (waiting.length === 0) return null
  const count =
    waiting.length === 1
      ? "One message waits"
      : `${waiting.length} messages wait`
  return (
    <div className="flex flex-col gap-2">
      {held && !writers.closed && (
        <Trace>
          <TraceLine>
            <TraceIcon>
              <PauseIcon />
            </TraceIcon>
            <TraceTitle className="whitespace-normal">
              {count} until you continue.
            </TraceTitle>
          </TraceLine>
          <div className="pl-6">
            <Button
              variant="outline"
              size="sm"
              className="text-meta"
              disabled={busy}
              onClick={actions.onContinue}
            >
              <PlayIcon data-icon="inline-start" />
              Continue
            </Button>
          </div>
        </Trace>
      )}
      <ul aria-label="Waiting messages" className="flex flex-col gap-3">
        {waiting.map((one) => (
          <li key={one.item.id}>
            <WaitingMessage
              waiting={one}
              steerable={steerable && !writers.closed}
              why={why}
              sendNow={sendNow}
              busy={busy}
              reader={reader}
              writer={writerOf(writers, one.item)}
              onOpenThread={onOpenThread}
              {...actions}
            />
          </li>
        ))}
      </ul>
    </div>
  )
}

function WaitingMessage({
  waiting,
  steerable,
  why,
  sendNow,
  busy,
  reader,
  onSendNow,
  onEdit,
  onRemove,
  editing,
  onEditing,
  writer,
  onOpenThread,
}: Omit<QueueActions, "onContinue"> & {
  waiting: Waiting
  steerable: boolean
  /** Why it cannot go now, if more than its place keeps it. */
  why?: ReturnType<typeof whyWaits>
  /** Send now's tooltip; none while the Agent works by itself, where it
   * is only sent. */
  sendNow?: string
  busy: boolean
  reader: ImageReader
  /** The other Thread whose Agent wrote it, if one did. */
  writer?: ListedThread | "gone"
  onOpenThread: Writers["onOpenThread"]
}) {
  // The keyed row outlives its editor. Its bubble still says what will
  // actually go, and the draft goes away with the row.
  const [draft, setDraft] = useState<string>()
  const body = waiting.item.body
  if (body.kind !== "message") return null
  const open = editing?.item === waiting.item.id
  const finish = () => {
    setDraft(undefined)
    onEditing()
  }
  // An Agent's waits on the left, where it shows once it is sent: the
  // Person's alone are on the right.
  const side = waiting.item.author.kind === "person" ? "end" : "start"
  return (
    <Message align={side}>
      <MessageContent>
        {writer && (
          <Writer
            thread={writer}
            answers={body.answers}
            tells={body.tells}
            align={side}
            from={body.from}
            onOpen={onOpenThread}
          />
        )}
        <MessageImages images={body.images} reader={reader} />
        {open ? (
          <EditWaiting
            text={draft ?? body.text}
            onChange={setDraft}
            back={editing.back}
            busy={busy}
            onSave={async (text) => {
              if (!(await onEdit(waiting, text))) return false
              finish()
              return true
            }}
            onCancel={finish}
          />
        ) : (
          body.text && (
            // The colour on the bubble, not its content, whose prose size
            // a colour given to it would take the place of.
            <Bubble
              variant="outline"
              align={side}
              className={cn("text-muted-foreground", THREAD_ZOOM)}
            >
              <BubbleContent className="border-dashed whitespace-pre-wrap">
                {body.text}
              </BubbleContent>
            </Bubble>
          )
        )}
        {!open && (
          // Quiet, as a sent message's own actions are: meta words, muted
          // until pointed at.
          <div
            className={cn(
              "-mt-1.5 flex gap-3 text-meta text-muted-foreground",
              side === "end" && "justify-end"
            )}
          >
            {why ? (
              <span title={why.title}>{why.word}</span>
            ) : (
              <span>{waitingWord(waiting)}</span>
            )}
            {steerable && (
              <Action
                disabled={busy}
                title={sendNow}
                onClick={() => onSendNow(waiting)}
              >
                Send now
              </Action>
            )}
            <Action disabled={busy} onClick={() => onEditing(waiting.item.id)}>
              Edit
            </Action>
            <Action disabled={busy} onClick={() => onRemove(waiting)}>
              Remove
            </Action>
          </div>
        )}
      </MessageContent>
    </Message>
  )
}

/** One of a waiting message's actions: a word, the foreground's colour
 * when pointed at or focused. */
export function Action(props: React.ComponentProps<"button">) {
  return (
    <button
      type="button"
      className="rounded-small transition-colors outline-none hover:text-foreground focus-visible:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-50"
      {...props}
    />
  )
}

/** A waiting message, open to change: Enter or Save keeps it, Escape or
 * Cancel leaves it as it was. It is the bubble it was, as tall as its
 * text, in the composer's values: the bubble's corner, a block's fill
 * and line, prose. */
export function EditWaiting({
  text,
  onChange,
  back,
  busy,
  onSave,
  onCancel,
}: {
  text: string
  onChange: (text: string) => void
  back?: () => void
  busy: boolean
  onSave: (text: string) => Promise<boolean>
  onCancel: () => void
}) {
  const field = useRef<HTMLTextAreaElement>(null)
  useLayoutEffect(() => {
    const box = field.current
    if (!box || !back) return
    // Up can come again while this same row is open.
    box.focus()
    return () => {
      if (document.activeElement === box) back()
    }
  }, [back])
  const enter = async () => {
    if (busy) return
    // Give the next keystroke to the Message box even on a slow machine.
    back?.()
    const to = document.activeElement
    const saved = await onSave(text)
    // On a refusal, return to the edit unless the Person moved on.
    if (!saved && back && document.activeElement === to && !to?.textContent)
      field.current?.focus()
  }
  return (
    <form
      className="flex w-full max-w-[80%] flex-col gap-2 self-end"
      onSubmit={(event) => {
        event.preventDefault()
        void onSave(text)
      }}
    >
      <Textarea
        ref={field}
        value={text}
        autoFocus
        aria-label="Waiting message"
        className="min-h-0 rounded-card border-border bg-block px-3.5 text-prose focus-visible:border-foreground/15 focus-visible:ring-0 md:text-prose dark:bg-block"
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            // Its own: not the drawer's, nor anything around it.
            event.stopPropagation()
            onCancel()
          }
          if (
            event.key === "Enter" &&
            !event.shiftKey &&
            !event.nativeEvent.isComposing
          ) {
            event.preventDefault()
            void enter()
          }
        }}
      />
      <div className="flex justify-end gap-1">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="text-meta"
          onClick={onCancel}
        >
          Cancel
        </Button>
        <Button type="submit" size="sm" className="text-meta" disabled={busy}>
          Save
        </Button>
      </div>
    </form>
  )
}
