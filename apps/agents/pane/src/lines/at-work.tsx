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
  return <Quiet parts={[line.words, line.then]} />
}
