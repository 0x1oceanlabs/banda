import { Spinner } from "@banda/ui/components/spinner"
import { Trace, TraceIcon, TraceLine } from "@banda/ui/components/trace"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { useNow } from "@banda/ui/hooks/use-now"
import { duration } from "@banda/ui/lib/words"
import { FADES } from "../entries/parts/RowTrigger"
import type { Doing, Live } from "../thread/timeline"
import { useThreadAround } from "../thread/context"
import { Quiet } from "./quiet"
import type { LineFacts, LineProps } from "./types"

export function WorkingIcon() {
  return <Spinner className="motion-reduce:animate-none" />
}

function step(doing: Doing) {
  switch (doing.kind) {
    case "asking":
      return "Waiting for you"
    case "thinking":
      return "Thinking"
    case "subagents":
      return doing.words
    case "calling":
      return [doing.said.verb, doing.said.subject].filter(Boolean).join(" ")
  }
}

/** On the Task card the step gets the available room. Only its text
 * fades, never the turn's clock. Tick here, outside the list of calls. */
export function LiveTitle({
  live: { turn, doing },
  facts: { name, escStops },
  failed,
}: {
  live: Live
  facts: LineFacts
  failed?: boolean
}) {
  const now = useNow(1000, turn.started !== undefined)
  const time =
    turn.started === undefined ? undefined : duration(now - turn.started)
  const clock = time ? `Working for ${time}` : `${name} is working…`
  const title = doing ? step(doing) : failed ? "Last step failed" : undefined
  return (
    <span className="group/working flex min-w-0 items-center gap-2 tabular-nums">
      {title && (
        <span className={FADES} title={title}>
          {!doing && failed ? (
            <span className="text-destructive">{title}</span>
          ) : (
            title
          )}
        </span>
      )}
      {time ? (
        <span className="shrink-0 whitespace-nowrap">
          {title ? `· ${time}` : clock}
        </span>
      ) : (
        !title && clock
      )}
      {escStops && <EscStops />}
    </span>
  )
}

/** A turn without a group to carry its clock. */
export function WorkingLine({ line, facts }: LineProps<"working">) {
  const { arc } = useThreadAround()
  // An Arc's head and its Stop say that it works: its line has no ring.
  if (arc) return <Quiet parts={[<LiveTitle live={line} facts={facts} />]} />
  return (
    <Trace>
      <TraceLine className="min-h-6">
        <TraceIcon>
          <WorkingIcon />
        </TraceIcon>
        <LiveTitle live={line} facts={facts} />
      </TraceLine>
    </Trace>
  )
}

/** The focused editor marks when it owns Escape. Show the key only
 * under the pointer in that same Thread (#2742, row 60). */
function EscStops() {
  const key = useKeyLabel()("agents.composer.stop")
  if (!key) return null
  return (
    <span className="hidden max-w-28 shrink-0 truncate text-meta group-[:hover]/working:[display:var(--stop-hint,none)]">
      · {key} to stop
    </span>
  )
}
