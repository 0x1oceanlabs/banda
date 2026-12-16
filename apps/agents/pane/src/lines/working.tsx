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
import type { LineProps } from "./types"

/**
 * The turn that runs, at its live edge (ADR 0058, decision 5): how long it
 * has worked, "Working for 45s", and what it does now: "· Running pnpm
 * test · 11s", "· 3 sub-agents at work" (ADR 0103, decision 19), or
 * "· Waiting for you". In the new window it ends with the key that stops
 * it, "· esc to stop" ({@link EscStops}).
 */
export function WorkingLine({ line, facts }: LineProps<"working">) {
  const { turn, doing } = line
  const { name, escStops } = facts
  const since = doing?.kind === "calling" ? doing.since : undefined
  const now = useNow(1000, turn.started !== undefined || since !== undefined)
  const title =
    turn.started === undefined
      ? `${name} is working…`
      : `Working for ${duration(now - turn.started)}`
  return (
    <Trace>
      <TraceLine status="running">
        <TraceIcon>
          <Spinner className="motion-reduce:animate-none" />
        </TraceIcon>
        <TraceTitle className="shrink-0 tabular-nums">{title}</TraceTitle>
        {doing && (
          <span className="min-w-0 truncate text-muted-foreground/70 tabular-nums">
            {"· "}
            {doing.kind === "asking" ? (
              "Waiting for you"
            ) : doing.kind === "thinking" ? (
              "Thinking"
            ) : doing.kind === "subagents" ? (
              doing.words
            ) : (
              <>
                {[doing.said.verb, doing.said.subject]
                  .filter(Boolean)
                  .join(" ")}
                {` · ${duration(now - doing.since)}`}
              </>
            )}
          </span>
        )}
        {escStops && <EscStops />}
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
      className="shrink-0 whitespace-nowrap text-muted-foreground/70"
    >
      · {key?.toLowerCase()} to stop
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
