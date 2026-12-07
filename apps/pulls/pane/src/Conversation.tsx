/**
 * What a pull request's Pane and an issue's draw alike: the pill of its
 * state, and its conversation on GitHub, the comments, the oldest first,
 * with the field that adds one as the Person.
 */
import type { Said } from "@banda/contract/pulls"
import { Button } from "@banda/ui/components/button"
import { Markdown } from "@banda/ui/components/markdown"
import { Textarea } from "@banda/ui/components/textarea"
import { problem, short } from "@banda/ui/lib/words"
import type { LucideIcon } from "lucide-react"
import { useState } from "react"

/** How a pull request or an issue stands, in its head: an icon in its
 * tone, and a word. */
export function Pill({
  Icon,
  tone,
  said,
}: {
  Icon: LucideIcon
  tone: string
  said: string
}) {
  return (
    <span className="inline-flex h-5 items-center gap-1 rounded-full px-1.5 font-medium text-foreground ring-1 ring-border ring-inset">
      <Icon className={`size-3 ${tone}`} />
      {said}
    </span>
  )
}

/** Says `body` there as the Person; refused, it throws GitHub's words. */
type Say = (body: string) => Promise<void>

export function Conversation({
  comments,
  now,
  say,
}: {
  comments: Said[]
  now: number
  say: Say
}) {
  return (
    <>
      {comments.length > 0 && (
        <section className="grid gap-2">
          <h2 className="text-meta font-medium text-muted-foreground">
            Conversation
          </h2>
          {comments.map((said, n) => (
            <article
              key={n}
              className="grid gap-1 rounded-control px-3 py-2.5 ring-1 ring-border ring-inset"
            >
              <div className="flex gap-2 text-meta text-muted-foreground">
                <span className="font-medium text-foreground">
                  {said.author || "Someone"}
                </span>
                <span>{short(said.at, now)}</span>
              </div>
              <Markdown>{said.body}</Markdown>
            </article>
          ))}
        </section>
      )}
      <CommentField say={say} />
    </>
  )
}

/** The field that comments on it as the Person: Ctrl+Enter sends. */
function CommentField({ say }: { say: Say }) {
  const [body, setBody] = useState("")
  const [busy, setBusy] = useState(false)
  const [refused, setRefused] = useState<string | null>(null)
  const send = async () => {
    if (!body.trim() || busy) return
    setBusy(true)
    setRefused(null)
    try {
      await say(body)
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
