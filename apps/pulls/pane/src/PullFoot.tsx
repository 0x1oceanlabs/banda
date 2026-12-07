/**
 * A pull request's foot and its comment field (ADR 0154, decision 5): the
 * engine's reason in words, the one next step as a button, the merge's
 * other ways under its arrow and the rest under `⋯`. Each click is the
 * Person's alone, with their own GitHub sign-in: an Agent has no tool for
 * any. A merge and a close ask once more; then the Pane reads it again.
 */
import type { Page, Step, Way, Work } from "@banda/contract/pulls"
import { Button } from "@banda/ui/components/button"
import {
  AlertDialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { Textarea } from "@banda/ui/components/textarea"
import { copyText } from "@banda/ui/lib/clipboard"
import { problem } from "@banda/ui/lib/words"
import { ChevronDownIcon, EllipsisIcon } from "lucide-react"
import { useState } from "react"

/** Takes a step on the pull request, as it stood at the commit `seen`;
 * refused, it throws GitHub's words. */
export type Act = (step: Step, seen?: string) => Promise<void>

/** A step, as its button or its item says it. */
export function stepWords(step: Step): string {
  switch (step.kind) {
    case "merge":
      return MERGE[step.way]
    case "merge_when_ready":
      return "Merge when ready"
    case "cancel_auto_merge":
      return "Cancel auto-merge"
    case "ready":
      return "Ready for review"
    case "draft":
      return "Convert to draft"
    case "close":
      return "Close pull request"
    case "reopen":
      return "Reopen"
    case "delete_branch":
      return "Delete branch"
    case "comment":
      return "Comment"
  }
}

const MERGE: Record<Way, string> = {
  squash: "Squash and merge",
  rebase: "Rebase and merge",
  merge: "Merge",
}

/** What a merge in `way` lands as, in the dialog's words. */
const LANDS: Record<Way, (page: Page) => string> = {
  squash: (page) =>
    `as one commit: “${page.snapshot.title} (#${page.pull.number})”.`,
  rebase: () => "its commits one by one, on top.",
  merge: () => "with a merge commit.",
}

/** What an Agent is asked for, as its button says it. */
const WORK: Record<Work, string> = {
  fix: "Fix with the Agent",
  resolve: "Resolve with the Agent",
  answer: "Answer with the Agent",
}

/** Writes `text` into the composer of `task`, or of a New Task: the
 * Person sends it. */
export type AskAgent = (text: string, task?: string) => void

/** The steps that ask once more before they are taken. */
const asks = (step: Step) => step.kind === "merge" || step.kind === "close"

export function PullFoot({
  page,
  act,
  open,
  ask,
}: {
  page: Page
  act: Act
  open: (address: string, outside: boolean) => void
  /** None where nothing in the window writes to a Task. */
  ask?: AskAgent
}) {
  const [busy, setBusy] = useState(false)
  // A refusal says itself until the page is read again.
  const [refusal, setRefused] = useState<{ on: Page; words: string } | null>(
    null
  )
  const refused = refusal?.on === page ? refusal.words : null
  const [asking, setAsking] = useState<Step | null>(null)
  const take = (step: Step) => {
    if (asks(step)) return setAsking(step)
    void taken(step)
  }
  const taken = async (step: Step) => {
    setAsking(null)
    setBusy(true)
    setRefused(null)
    try {
      await act(step, page.head_oid)
    } catch (error) {
      setRefused({ on: page, words: problem(error, stepWords(step)) })
    } finally {
      setBusy(false)
    }
  }
  const next = page.next.act
  // The arrow beside a merge: the same step in each way allowed.
  const ways =
    next && (next.kind === "merge" || next.kind === "merge_when_ready")
      ? page.ways.map((way) => ({ way, step: { ...next, way } }))
      : []
  const more = page.more ?? []
  // An older engine, as another machine's, says no Agent's work.
  const work = ask && page.next.agent
  return (
    <footer className="flex shrink-0 flex-wrap items-center gap-2 border-t px-3 py-2.5">
      <span
        role={refused ? "alert" : undefined}
        className={`min-w-0 text-meta ${refused ? "text-destructive" : "text-muted-foreground"}`}
      >
        {refused ?? page.next.why}
      </span>
      <span className="ml-auto flex items-center gap-1">
        {work && (
          <Button
            size="sm"
            variant="outline"
            onClick={() => ask(work.words, page.task)}
          >
            {WORK[work.kind]}
          </Button>
        )}
        {next && (
          <span className="flex items-center gap-px">
            <Button
              size="sm"
              variant={variantOf(next)}
              disabled={busy}
              onClick={() => take(next)}
            >
              {stepWords(next)}
            </Button>
            {ways.length > 1 && (
              <DropdownMenu>
                <DropdownMenuTrigger
                  disabled={busy}
                  render={
                    <Button
                      size="icon-sm"
                      variant={variantOf(next)}
                      aria-label="Other ways to merge"
                    >
                      <ChevronDownIcon />
                    </Button>
                  }
                />
                <DropdownMenuContent align="end">
                  {ways.map(({ way, step }) => (
                    <DropdownMenuItem key={way} onClick={() => take(step)}>
                      {next.kind === "merge"
                        ? MERGE[way]
                        : `When ready: ${MERGE[way].toLowerCase()}`}
                    </DropdownMenuItem>
                  ))}
                </DropdownMenuContent>
              </DropdownMenu>
            )}
          </span>
        )}
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button size="icon-sm" variant="ghost" aria-label="More">
                <EllipsisIcon />
              </Button>
            }
          />
          <DropdownMenuContent align="end" className="min-w-48">
            {more.map((step) => (
              <DropdownMenuItem
                key={step.kind}
                disabled={busy}
                onClick={() => take(step)}
              >
                {/* A merge here is one GitHub lets through a failed check. */}
                {step.kind === "merge" ? "Merge anyway" : stepWords(step)}
                {asks(step) && "…"}
              </DropdownMenuItem>
            ))}
            {more.length > 0 && <DropdownMenuSeparator />}
            <DropdownMenuItem onClick={() => void copyText(page.url)}>
              Copy address
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => open(page.url, true)}>
              Open on GitHub
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </span>
      <Ask
        page={page}
        step={asking}
        done={() => setAsking(null)}
        take={(step) => void taken(step)}
      />
    </footer>
  )
}

/** The button's look: the merge stands out, a way back is quiet. */
function variantOf(step: Step) {
  switch (step.kind) {
    case "merge":
      return "default"
    case "delete_branch":
    case "reopen":
      return "ghost"
    default:
      return "outline"
  }
}

/** The question a merge or a close asks once more. Enter takes it, Esc
 * leaves it. */
function Ask({
  page,
  step,
  done,
  take,
}: {
  page: Page
  step: Step | null
  done: () => void
  take: (step: Step) => void
}) {
  // Its words stay as it fades out.
  const [said, setSaid] = useState(step)
  if (step && step !== said) setSaid(step)
  const { number } = page.pull
  const { base, additions, deletions, failed = [] } = page.snapshot
  const [title, words] =
    said?.kind === "merge"
      ? [
          `${MERGE[said.way]} #${number} into ${base}?`,
          // A merge past a failed check names it.
          `${failed.length > 0 ? `${failed.join(", ")} failed. ` : ""}+${additions} −${deletions}, ${LANDS[said.way](page)}`,
        ]
      : [`Close #${number} without merging?`, "It can be reopened."]
  return (
    <AlertDialog
      open={step !== null}
      onOpenChange={(open) => {
        if (!open) done()
      }}
    >
      <DialogContent showCloseButton={false}>
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription>{words}</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button type="button" variant="outline" onClick={done}>
            Cancel
          </Button>
          <Button
            type="button"
            autoFocus
            variant={said?.kind === "close" ? "destructive" : "default"}
            onClick={() => step && take(step)}
          >
            {said ? stepWords(said) : ""}
          </Button>
        </DialogFooter>
      </DialogContent>
    </AlertDialog>
  )
}

/** The field that comments on it as the Person: Ctrl+Enter sends. */
export function CommentField({ act }: { act: Act }) {
  const [body, setBody] = useState("")
  const [busy, setBusy] = useState(false)
  const [refused, setRefused] = useState<string | null>(null)
  const send = async () => {
    if (!body.trim() || busy) return
    setBusy(true)
    setRefused(null)
    try {
      await act({ kind: "comment", body })
      setBody("")
    } catch (error) {
      setRefused(problem(error, "the comment"))
    } finally {
      setBusy(false)
    }
  }
  return (
    <div className="grid gap-1.5">
      <Textarea
        aria-label="Comment on GitHub"
        placeholder="Comment on GitHub…"
        value={body}
        disabled={busy}
        onChange={(event) => setBody(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
            event.preventDefault()
            void send()
          }
        }}
      />
      {(body.trim() || refused) && (
        <div className="flex items-center gap-2">
          {refused && (
            <span role="alert" className="text-meta text-destructive">
              {refused}
            </span>
          )}
          <Button
            size="sm"
            className="ml-auto"
            disabled={busy || !body.trim()}
            onClick={() => void send()}
          >
            Comment
          </Button>
        </div>
      )}
    </div>
  )
}
