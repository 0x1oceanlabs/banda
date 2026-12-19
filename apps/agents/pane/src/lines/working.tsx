import { useRef, useSyncExternalStore } from "react"
import { Spinner } from "@banda/ui/components/spinner"
import {
  Trace,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { useNow } from "@banda/ui/hooks/use-now"
import { duration } from "@banda/ui/lib/words"
import { useThreadAround } from "../thread/context"
import { FADES } from "../entries/parts/RowTrigger"
import type { Doing, Live } from "../thread/timeline"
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
          {title ? `· ${time}` : `Working for ${time}`}
        </span>
      ) : (
        !title && `${name} is working…`
      )}
      {escStops && <EscStops />}
    </span>
  )
}

/** A turn without a group to carry its clock. The old window keeps
 * the call's own duration beside the turn's (ADR 0058, decision 5). */
export function WorkingLine({ line, facts }: LineProps<"working">) {
  const { card } = useThreadAround()
  const { turn, doing } = line
  const since = doing?.kind === "calling" ? doing.since : undefined
  const now = useNow(
    1000,
    !card && (turn.started !== undefined || since !== undefined)
  )
  return (
    <Trace>
      <TraceLine
        status={card ? undefined : "running"}
        className={card ? "min-h-6" : undefined}
      >
        <TraceIcon>
          <WorkingIcon />
        </TraceIcon>
        {card ? (
          <LiveTitle live={line} facts={facts} />
        ) : (
          <>
            <TraceTitle className="shrink-0 tabular-nums">
              {turn.started === undefined
                ? `${facts.name} is working…`
                : `Working for ${duration(now - turn.started)}`}
            </TraceTitle>
            {doing && (
              <span className="min-w-0 truncate text-muted-foreground/70 tabular-nums">
                {"· "}
                {step(doing)}
                {since !== undefined && ` · ${duration(now - since)}`}
              </span>
            )}
          </>
        )}
      </TraceLine>
    </Trace>
  )
}

/** "· esc to stop", while the focus is in the Thread's message box, whose
 * key it is: from anywhere else Esc stops nothing, nor while a list open in
 * the box takes it, and it says nothing (#2742, row 60). */
function EscStops() {
  const key = useKeyLabel()("agents.composer.stop")
  const at = useRef<HTMLSpanElement>(null)
  const writing = useSyncExternalStore(onWriting, () => {
    const focused = document.activeElement
    return (
      focused instanceof HTMLElement &&
      focused.isContentEditable &&
      !focused.hasAttribute("aria-haspopup") &&
      focused.closest("[data-chat]") !== null &&
      at.current?.closest("[data-focused]")?.contains(focused) === true
    )
  })
  return (
    <span
      ref={at}
      hidden={!writing || !key}
      className="max-w-28 shrink-0 truncate text-meta group-[:not(:hover)]/working:hidden"
    >
      · {key} to stop
    </span>
  )
}

/** What may change it: the focus, and a key, which opens a list or shuts
 * it: read as the key goes up, when the box says so. */
const WRITING = ["focusin", "focusout", "keyup"] as const

function onWriting(changed: () => void) {
  for (const type of WRITING) document.addEventListener(type, changed)
  return () => {
    for (const type of WRITING) document.removeEventListener(type, changed)
  }
}
