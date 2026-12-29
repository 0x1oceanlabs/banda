import { Satellite } from "@banda/ui/components/satellite"
import {
  Trace,
  TraceIcon,
  TraceLine,
  TraceTitle,
} from "@banda/ui/components/trace"
import { CrewGlyph } from "../entries/crew"
import { useThreadAround } from "../thread/context"
import { Quiet } from "./quiet"
import type { LineProps } from "./types"

/**
 * Sub-agents at work when no turn runs (ADR 0103, decision 19): the live
 * line stays at the Thread's end, a working satellite in its spinner's
 * place and no clock, as the one clock is a running turn's (decision 20):
 * "Reviewer is at work · Claude goes on when it ends"; a Crew's with its
 * glyph, "Crew audit-routes is at work · Fix 4/7 · Claude goes on when it
 * ends".
 */
export function AtWorkLine({ line }: LineProps<"at-work">) {
  const { arc } = useThreadAround()
  if (arc) return <Quiet parts={[line.words, line.then]} />
  return (
    <Trace>
      <TraceLine status="running">
        <TraceIcon>
          {line.crew ? (
            <CrewGlyph state="working" />
          ) : (
            <Satellite state="working" size={10} />
          )}
        </TraceIcon>
        <TraceTitle>{line.words}</TraceTitle>
        {/* Sized from nothing, so a narrow Thread cuts it before the title. */}
        <span className="min-w-0 flex-1 truncate text-muted-foreground/70">
          {"· "}
          {line.then}
        </span>
      </TraceLine>
    </Trace>
  )
}
