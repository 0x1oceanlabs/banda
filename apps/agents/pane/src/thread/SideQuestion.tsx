/** The live Question above its discussion. This is a way back to the
 * card, never another form, and in particular cannot grant permission. */
import { useState } from "react"
import { ArrowUpRightIcon, ChevronDownIcon, ChevronUpIcon } from "lucide-react"
import { Button } from "@banda/ui/components/button"
import { cn } from "@banda/ui/lib/utils"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import { AskMark } from "../asking/AskMark"
import { CHAT } from "./chat-layout"
import { type Source, useSource } from "./Outcome"
import type { ThreadState } from "./state"

function Heading({
  card,
  last,
  jump,
}: {
  card: Source
  last?: string
  jump: () => void
}) {
  const { title, who, detail, choices, about, permission, other } = card
  const more = about || detail || choices.length > 0
  // Start open even in a reused tab. Fold on the first new message,
  // then let the Person keep the details in sight if they wish.
  const [start] = useState(last)
  const [chosen, setChosen] = useState<boolean>()
  const expanded = chosen ?? start === last
  const label = permission ? "Permission" : "Question"
  const line = (
    <span
      className={cn(
        "min-w-0 text-ui font-semibold wrap-anywhere",
        more && !expanded && "line-clamp-2"
      )}
    >
      {title}
    </span>
  )
  return (
    <section className={CHAT.question} aria-label="Question under discussion">
      <div className="flex min-h-0 flex-col gap-1 border-b pb-2.5">
        <div className="flex items-center gap-1.5 text-meta text-muted-foreground">
          <span className="flex shrink-0 items-center gap-1.5 text-attention">
            <AskMark other={other} />
            {label}
          </span>
          {who && <span className="truncate">· {who}</span>}
          <Button
            size="xs"
            variant="ghost"
            className="-mr-2 ml-auto"
            onClick={jump}
          >
            Go to question <ArrowUpRightIcon />
          </Button>
        </div>
        <div className="max-h-44 overflow-y-auto overscroll-contain">
          {more ? (
            <button
              type="button"
              className="flex w-full items-start justify-between gap-2 rounded-control text-left hover:text-primary"
              aria-expanded={expanded}
              onClick={() => setChosen(!expanded)}
            >
              {line}
              {expanded ? (
                <ChevronUpIcon className="mt-1 size-3.5 shrink-0 text-muted-foreground" />
              ) : (
                <ChevronDownIcon className="mt-1 size-3.5 shrink-0 text-muted-foreground" />
              )}
            </button>
          ) : (
            line
          )}
          {more && expanded && (
            <div className="mt-1 flex flex-col gap-1 text-ui wrap-anywhere text-muted-foreground">
              {about && <p>{about}</p>}
              {detail && (
                <pre className="font-mono text-code whitespace-pre-wrap">
                  {detail}
                </pre>
              )}
              {choices.length > 0 && (
                <ul className="list-disc space-y-0.5 pl-4">
                  {choices.map((name, i) => (
                    <li key={i}>{name}</li>
                  ))}
                </ul>
              )}
            </div>
          )}
        </div>
      </div>
    </section>
  )
}

export function useSideQuestion(
  project: string,
  thread: string | null,
  state: ThreadState | undefined,
  reveal: () => void
) {
  const { card, proposed, choose, pending } = useSource(
    project,
    thread,
    state?.sideOf
  )
  const jump = () => {
    reveal()
    card?.go()
  }
  const note =
    card &&
    (card.permission
      ? "Only you can grant permission on the card."
      : "Messages here leave the question open.")
  const heading = (card || pending) && (
    <>
      {card && (
        <Heading
          key={card.id}
          card={card}
          last={state?.turns.at(-1)?.id}
          jump={jump}
        />
      )}
      {pending && (
        <Dialog
          open
          onOpenChange={(open) => {
            if (!open) choose(false)
          }}
        >
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Switch question?</DialogTitle>
              <DialogDescription>
                {proposed ? (
                  <>
                    <span className="mb-2 line-clamp-3 font-medium wrap-anywhere text-foreground">
                      {proposed.title}
                    </span>
                    Your draft stays in the message box. Nothing gets sent.
                  </>
                ) : (
                  "Waiting for the question…"
                )}
              </DialogDescription>
            </DialogHeader>
            <DialogFooter>
              <Button variant="outline" onClick={() => choose(false)}>
                Stay here
              </Button>
              <Button disabled={!proposed} onClick={() => choose(true)}>
                Switch question
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      )}
    </>
  )
  return { heading, note, jump }
}
