/**
 * A Person's answer to their Agent's Question, posted on the page it
 * decides (#3445, #4297; Roma's B of 2026-12-18).
 *
 * `PostBlock`, over the answers of a Question with a page: a switch, on
 * as each Question comes, "Also post on owner/repo#12" with whether the
 * page is public or private once pulls read it, and with it on, the words
 * whole as they go. The Person's own words on a public page are said to
 * go as written. Off, nothing goes and the words hide.
 *
 * `PostedLine`, under the answered Question's line: posting, posted with
 * its comment a click away, or not posted with why and Post again. The
 * answer stands either way. A post nothing came back of in three minutes,
 * as when the engine stopped while it went, may go again too.
 */
import type { Participant, ProjectId } from "@banda/contract"
import type { Field, ItemId, Posted } from "@banda/contract/agents"
import { Badge } from "@banda/ui/components/badge"
import { Button } from "@banda/ui/components/button"
import { Spinner } from "@banda/ui/components/spinner"
import { Switch } from "@banda/ui/components/switch"
import { useAct } from "@banda/ui/hooks/use-act"
import { CircleCheckIcon, CircleXIcon, ExternalLinkIcon } from "lucide-react"
import { useEffect, useState } from "react"
import { useThreadAround } from "../thread/context"
import type { Values } from "./form"
import {
  ANSWERED_IN,
  ownWords,
  pageName,
  postAnswer,
  postsAgain,
} from "./post-answer"

export function PostBlock({
  page,
  isPrivate,
  on,
  onSwitch,
  title,
  form,
  values,
  disabled,
}: {
  /** The page it decides, whole. */
  page: string
  /** Whether its repository is private; unknown until pulls read it. */
  isPrivate?: boolean
  /** Whether the answer goes. */
  on: boolean
  onSwitch: (on: boolean) => void
  /** What it asks. */
  title: string
  /** Its form, and what is filled in now. */
  form: Field[]
  values: Values
  disabled: boolean
}) {
  const name = pageName(page)
  const answer = on ? postAnswer(form, values) : undefined
  const own = on && ownWords(values) !== undefined
  return (
    <div className="mt-3 flex flex-col gap-2 rounded-control border px-3 py-2">
      <div className="flex min-w-0 items-center gap-2 text-meta">
        {disabled ? (
          <Switch label={`Also post on ${name}`} on={on} disabled />
        ) : (
          <Switch label={`Also post on ${name}`} on={on} onChange={onSwitch} />
        )}
        <span className="shrink-0 text-muted-foreground">Also post on</span>
        <span title={page} className="min-w-0 truncate font-medium">
          {name}
        </span>
        {isPrivate !== undefined && (
          <Badge variant="outline">{isPrivate ? "private" : "public"}</Badge>
        )}
      </div>
      {/* The words as `postWords` makes them, drawn as the page draws
          them: the question in bold, the answer, and where. */}
      {answer !== undefined && (
        <div className="flex flex-col gap-0.5 text-ui wrap-break-word">
          <p className="font-semibold">{title}</p>
          <p className="whitespace-pre-wrap">{answer}</p>
          <p className="text-meta text-muted-foreground">{ANSWERED_IN}</p>
        </div>
      )}
      {own && isPrivate === false && (
        <p className="text-meta text-attention">
          Your own words go out as written, on a public page.
        </p>
      )}
    </div>
  )
}

/** How long a post may go before it is offered again: longer than pulls
 * takes at most, its two asks of GitHub half a minute each, after the
 * posts before it. */
const STUCK_MS = 180_000

export function PostedLine({
  item,
  project: its,
  page,
  posted,
  answeredBy,
}: {
  item: ItemId
  /** Its Project, where it is not the Thread's. */
  project?: ProjectId
  page: string
  posted: Posted
  /** Who answered: only they may post it again (#4366). */
  answeredBy?: Participant
}) {
  const { engine, acts, project: thread, person } = useThreadAround()
  const project = its ?? thread
  const { busy, problem, act } = useAct()
  const name = pageName(page)
  const posting = posted.state === "posting"
  // Each try waits its three minutes anew before it is offered again.
  const [tries, setTries] = useState(0)
  const [lateTry, setLateTry] = useState<number>()
  useEffect(() => {
    if (!posting) return
    const timer = setTimeout(() => setLateTry(tries), STUCK_MS)
    return () => clearTimeout(timer)
  }, [posting, tries])
  const late = posting && lateTry === tries
  // Another Person of a shared Task sees how it went, and no button. A
  // Question of another Project its own engine named who answered, as
  // it decides: there it is offered, as before (#4366).
  const reader = its === undefined ? person : undefined
  const again = postsAgain(answeredBy, reader) && (
    <Button
      size="xs"
      variant="outline"
      disabled={busy}
      onClick={() => {
        setTries((n) => n + 1)
        void act(() => engine.command("agents.post", { item }, project))
      }}
    >
      Post again
    </Button>
  )
  return (
    <div className="flex min-w-0 flex-col gap-0.5 pl-3.5 text-meta">
      {posting ? (
        <span className="flex flex-wrap items-center gap-2 text-muted-foreground">
          <Spinner className="size-3.5" />
          {`Posting on ${name}…`}
          {late && again}
        </span>
      ) : posted.state === "posted" ? (
        <span className="flex items-center gap-2 text-muted-foreground">
          <CircleCheckIcon aria-hidden className="size-3.5 text-added" />
          {`Posted on ${name}`}
          <Button
            size="icon-xs"
            variant="ghost"
            aria-label={`Open the comment on ${name}`}
            onClick={() => acts.openLink(posted.url)}
          >
            <ExternalLinkIcon />
          </Button>
        </span>
      ) : (
        <span className="flex items-start gap-2">
          <CircleXIcon
            aria-hidden
            className="mt-0.5 size-3.5 shrink-0 text-destructive"
          />
          <span className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
            <span className="text-muted-foreground">
              {`Not posted on ${name}: ${posted.why}`}
            </span>
            {again}
          </span>
        </span>
      )}
      {problem && (
        <p role="alert" className="text-destructive">
          {problem}
        </p>
      )}
    </div>
  )
}
