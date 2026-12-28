import type { Failure } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { CopyButton } from "@banda/ui/components/copy-button"
import {
  Trace,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import { useNow } from "@banda/ui/hooks/use-now"
import { sleeps } from "@banda/ui/lib/later"
import { useThreadAround } from "../thread/context"
import { refusedAsAsked } from "../list/marks"
import { pausedUntil } from "../thread/Later"
import { stoppedOn } from "../thread/moves"
import { stopWords } from "../thread/starts-on"
import { LimitCard, LimitPassed } from "./limit"
import { PausedLine } from "./paused"
import { Quiet } from "./quiet"
import type { LineProps } from "./types"
import { CircleAlertIcon, CircleSlashIcon, RotateCcwIcon } from "lucide-react"

/** A turn that did not finish: why, what to do about it, and Try again
 * when its message can be sent again. One that failed says so in plain
 * words beside a red icon (ADR 0058, decision 1); one whose Harness
 * declined its command says so quietly. One that failed because
 * its Person must sign in offers the ways to, while it can go again. One
 * a usage limit stopped is a pause: its card (ADR 0078, decision 6). */
export function EndedLine({ line, facts }: LineProps<"ended">) {
  const { turn } = line
  const { answering: busy, later } = facts
  const { acts } = useThreadAround()
  const again = turn.can.retry && !facts.closed
  const onRetry = again ? () => acts.retry(turn) : undefined
  const failure = turn.failure
  // One whose Harness declined its Person's command broke nothing: a
  // quiet line, as one stopped (#4733).
  const refused = refusedAsAsked(failure)
  const failed = turn.state === "failed" && !refused
  const limit = again && failure?.class === "usage_limit" ? failure : undefined
  const now = useNow(60_000, limit !== undefined)
  if (limit) {
    // The reset the limit said, else the one its limits read say. No reset
    // brings back an account that is stopped itself.
    const here = facts.moves?.same.find((move) => move.on)
    // The card's words are of the account the Task is on. Its Person may have
    // put it on another since: that one goes on, or its own limit is out.
    const moved = here !== undefined && here.harness.id !== turn.harness
    const stop = moved && here.out ? undefined : stopWords(limit.account)
    if (stop && moved)
      return (
        <LimitPassed turn={turn} stop={stop}>
          <Button
            variant="outline"
            size="xs"
            disabled={busy}
            onClick={() => acts.retryOn(turn, here.harness.id)}
          >
            Go on with {here.harness.name}
          </Button>
        </LimitPassed>
      )
    const resets = stop ? undefined : (limit.until ?? here?.out?.until)
    // Said in a line, where it is the turn that goes on.
    const paused = pausedUntil(turn, later, now)
    const card = (
      <LimitCard
        turn={turn}
        stop={stop}
        moves={stop && facts.moves ? stoppedOn(facts.moves) : facts.moves}
        until={resets !== undefined && resets > now ? resets : undefined}
        waits={!stop && sleeps(later, now)}
        quiet={paused !== undefined}
        busy={busy}
        now={now}
      />
    )
    return paused ? (
      <PausedLine
        until={paused}
        now={now}
        turn={turn}
        moves={facts.moves}
        busy={busy}
      >
        {card}
      </PausedLine>
    ) : (
      card
    )
  }
  // One the Thread went on from already, on another account or by trying
  // again: a quiet line of what happened, not a failure.
  if (failure?.class === "usage_limit")
    return <LimitPassed turn={turn} stop={stopWords(failure.account)} />
  const signsIn = failure?.class === "sign_in" && onRetry !== undefined
  const advice = !signsIn && failure && adviceFor(failure)
  // What a failure said, to paste elsewhere: an issue, another Task.
  const said = failed ? turn.reason : undefined
  // One that was stopped broke nothing: the talk's grey line, with its way
  // to go again after its words (#5716).
  if (!failed && !advice && !signsIn)
    return (
      <Quiet
        parts={[turn.reason ?? "Stopped."]}
        act={
          onRetry && (
            <Button
              variant="ghost"
              size="xs"
              className="-my-1"
              disabled={busy}
              onClick={onRetry}
            >
              <RotateCcwIcon data-icon="inline-start" />
              Try again
            </Button>
          )
        }
      />
    )
  return (
    <Trace>
      {/* Its way on stands after its words, on their line (#5716). */}
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <TraceLine
          status={failed ? "error" : undefined}
          className={failed ? "text-foreground" : undefined}
        >
          <TraceIcon>
            {turn.state === "stopped" || refused ? (
              <CircleSlashIcon />
            ) : (
              <CircleAlertIcon />
            )}
          </TraceIcon>
          <TraceTitle className="whitespace-normal">
            {turn.reason ?? (failed ? "This turn failed." : "Stopped.")}
          </TraceTitle>
        </TraceLine>
        {(advice || onRetry || said) && (
          <div className="flex flex-wrap items-center gap-2">
            {advice && (
              <span className="text-meta text-muted-foreground">{advice}</span>
            )}
            {onRetry && (
              <Button
                variant="outline"
                size="xs"
                disabled={busy}
                onClick={onRetry}
              >
                <RotateCcwIcon data-icon="inline-start" />
                Try again
              </Button>
            )}
            {said && (
              <CopyButton
                text={said}
                label="Copy what it said"
                className="text-muted-foreground"
              />
            )}
          </div>
        )}
      </div>
      {signsIn && <div className="pl-6">{acts.signIn(turn)}</div>}
    </Trace>
  )
}

/** What a Person can do about a failure, beyond trying again. */
function adviceFor(failure: Failure): string | undefined {
  switch (failure.class) {
    case "sign_in":
      return "Sign in from a terminal, then try again."
    // One that can go again is a card; one that cannot went already.
    case "usage_limit":
    case "harness_stopped":
    case "provider":
      return undefined
  }
}
